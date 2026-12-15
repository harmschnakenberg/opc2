use super::{ApiState, CreatedIdResponse};
use crate::{db::AuthUser, models::SetpointViewConfig, opcua_worker::OpcUaWorker};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct UpsertSetpointItemInput {
    pub description: Option<String>,
    pub actual_tag_id: i64,
    pub setpoint_tag_id: i64,
    pub min_val: f64,
    pub max_val: f64,
    pub sort_order: Option<i64>,
}

#[derive(Deserialize)]
pub struct UpsertSetpointViewRequest {
    pub title: String,
    pub items: Vec<UpsertSetpointItemInput>,
}

#[derive(Deserialize)]
pub struct WriteSetpointRequest {
    pub value: f64,
}

#[derive(Serialize)]
pub struct SetpointItemViewDto {
    pub id: i64,
    pub view_id: i64,
    pub description: String,
    pub actual_tag_id: i64,
    pub actual_tag_name: String,
    pub actual_unit: Option<String>,
    pub setpoint_tag_id: i64,
    pub setpoint_tag_name: String,
    pub setpoint_type: Option<String>,
    pub setpoint_unit: Option<String>,
    pub min_val: f64,
    pub max_val: f64,
    pub sort_order: i64,
    pub min_write_role: String,
    pub can_write: bool,
}

#[derive(Serialize)]
pub struct SetpointViewDetailDto {
    pub id: i64,
    pub title: String,
    pub items: Vec<SetpointItemViewDto>,
}

#[derive(Serialize)]
pub struct WriteSetpointResponse {
    pub item_id: i64,
    pub setpoint_tag_id: i64,
    pub value: f64,
}

/// List all setpoint views.
pub(super) async fn list_setpoints(State(state): State<ApiState>) -> Response {
    match state.db.get_all_setpoint_views().await {
        Ok(views) => Json::<Vec<SetpointViewConfig>>(views).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Get details of a specific setpoint view, including its items.
pub(super) async fn get_setpoint_detail(
    State(state): State<ApiState>,
    Extension(user): Extension<AuthUser>,
    Path(setpoint_id): Path<i64>,
) -> Response {
    let view = match state.db.get_setpoint_view_by_id(setpoint_id).await {
        Ok(Some(v)) => v,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                format!("Setpoint-Seite mit id={} nicht gefunden.", setpoint_id),
            )
                .into_response();
        }
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    let raw_items = match state.db.get_setpoint_items_for_view(setpoint_id).await {
        Ok(items) => items,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    let user_role = user.parsed_role();
    let mut dto_items = Vec::with_capacity(raw_items.len());

    for item in raw_items {
        let actual_tag = state
            .db
            .get_tag_by_id(item.actual_tag_id)
            .await
            .ok()
            .flatten();
        let sp_tag = state
            .db
            .get_tag_by_id(item.setpoint_tag_id)
            .await
            .ok()
            .flatten();

        let min_role_str = sp_tag
            .as_ref()
            .and_then(|t| t.min_write_role.as_deref())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("operator")
            .to_string();

        let can_write = sp_tag.as_ref().map(|t| t.writable).unwrap_or(false)
            && user_role
                .can_write_setpoint(sp_tag.as_ref().and_then(|t| t.min_write_role.as_deref()));

        dto_items.push(SetpointItemViewDto {
            id: item.id,
            view_id: item.view_id,
            description: item.description,
            actual_tag_id: item.actual_tag_id,
            actual_tag_name: actual_tag
                .as_ref()
                .map(|t| t.name.clone())
                .unwrap_or_else(|| format!("Tag #{}", item.actual_tag_id)),
            actual_unit: actual_tag.and_then(|t| t.unit),
            setpoint_tag_id: item.setpoint_tag_id,
            setpoint_tag_name: sp_tag
                .as_ref()
                .map(|t| t.name.clone())
                .unwrap_or_else(|| format!("Tag #{}", item.setpoint_tag_id)),
            setpoint_unit: sp_tag.clone().and_then(|t| t.unit),
            setpoint_type: sp_tag
                .clone()
                .and_then(|t| Some(t.data_type.as_db_str().to_string())),
            min_val: item.min_val,
            max_val: item.max_val,
            sort_order: item.sort_order,
            min_write_role: min_role_str,
            can_write,
        });
    }

    Json(SetpointViewDetailDto {
        id: view.id,
        title: view.title,
        items: dto_items,
    })
    .into_response()
}

/// Validate the input items and resolve tag IDs to actual tag data. Returns a vector of tuples containing the resolved data.
async fn validate_and_resolve_items(
    state: &ApiState,
    raw_items: &[UpsertSetpointItemInput],
) -> Result<Vec<(String, i64, i64, f64, f64, i64)>, Response> {
    let mut resolved = Vec::with_capacity(raw_items.len());

    for (idx, item) in raw_items.iter().enumerate() {
        if !item.min_val.is_finite() || !item.max_val.is_finite() || item.max_val < item.min_val {
            return Err((
                StatusCode::BAD_REQUEST,
                format!(
                    "Zeile {}: Ungültiger Grenzwertbereich (min={}, max={}).",
                    idx + 1,
                    item.min_val,
                    item.max_val
                ),
            )
                .into_response());
        }

        let actual_tag = match state.db.get_tag_by_id(item.actual_tag_id).await {
            Ok(Some(t)) => t,
            Ok(None) => {
                return Err((
                    StatusCode::BAD_REQUEST,
                    format!("Ist-Tag mit id={} nicht gefunden.", item.actual_tag_id),
                )
                    .into_response());
            }
            Err(e) => {
                return Err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response())
            }
        };

        let sp_tag = match state.db.get_tag_by_id(item.setpoint_tag_id).await {
            Ok(Some(t)) => t,
            Ok(None) => {
                return Err((
                    StatusCode::BAD_REQUEST,
                    format!("Soll-Tag mit id={} nicht gefunden.", item.setpoint_tag_id),
                )
                    .into_response());
            }
            Err(e) => {
                return Err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response())
            }
        };

        if !sp_tag.writable {
            return Err((
                StatusCode::BAD_REQUEST,
                format!(
                    "Tag '{}' (#{}) ist nicht als schreibbar markiert.",
                    sp_tag.name, sp_tag.id
                ),
            )
                .into_response());
        }

        let desc = item
            .description
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| sp_tag.name.clone());

        resolved.push((
            desc,
            actual_tag.id,
            sp_tag.id,
            item.min_val,
            item.max_val,
            item.sort_order.unwrap_or(idx as i64),
        ));
    }

    Ok(resolved)
}

/// Create a new setpoint view along with its items.
pub(super) async fn create_setpoint_view(
    State(state): State<ApiState>,
    Json(payload): Json<UpsertSetpointViewRequest>,
) -> Response {
    let title = payload.title.trim();
    if title.is_empty() {
        return (StatusCode::BAD_REQUEST, "Titel darf nicht leer sein.").into_response();
    }

    let items = match validate_and_resolve_items(&state, &payload.items).await {
        Ok(list) => list,
        Err(resp) => return resp,
    };

    let mut tx = match state.db.config_pool.begin().await {
        Ok(tx) => tx,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    let view_id = match sqlx::query("INSERT INTO setpoint_views (title) VALUES (?)")
        .bind(title)
        .execute(&mut *tx)
        .await
    {
        Ok(r) => r.last_insert_rowid(),
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    for (desc, actual_id, sp_id, min_v, max_v, sort_ord) in items {
        if let Err(e) = sqlx::query(
            "INSERT INTO setpoint_items (view_id, description, actual_tag_id, setpoint_tag_id, min_val, max_val, sort_order)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(view_id)
        .bind(desc)
        .bind(actual_id)
        .bind(sp_id)
        .bind(min_v)
        .bind(max_v)
        .bind(sort_ord)
        .execute(&mut *tx)
        .await
        {
            return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
        }
    }

    if let Err(e) = tx.commit().await {
        return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
    }

    (StatusCode::CREATED, Json(CreatedIdResponse { id: view_id })).into_response()
}

/// Update an existing setpoint view and its items.
pub(super) async fn update_setpoint_view(
    State(state): State<ApiState>,
    Path(setpoint_id): Path<i64>,
    Json(payload): Json<UpsertSetpointViewRequest>,
) -> Response {
    let title = payload.title.trim();
    if title.is_empty() {
        return (StatusCode::BAD_REQUEST, "Titel darf nicht leer sein.").into_response();
    }

    match state.db.get_setpoint_view_by_id(setpoint_id).await {
        Ok(Some(_)) => {}
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                format!("Setpoint-Seite mit id={} nicht gefunden.", setpoint_id),
            )
                .into_response();
        }
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }

    let items = match validate_and_resolve_items(&state, &payload.items).await {
        Ok(list) => list,
        Err(resp) => return resp,
    };

    let mut tx = match state.db.config_pool.begin().await {
        Ok(tx) => tx,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    if let Err(e) = sqlx::query("UPDATE setpoint_views SET title = ? WHERE id = ?")
        .bind(title)
        .bind(setpoint_id)
        .execute(&mut *tx)
        .await
    {
        return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
    }

    if let Err(e) = sqlx::query("DELETE FROM setpoint_items WHERE view_id = ?")
        .bind(setpoint_id)
        .execute(&mut *tx)
        .await
    {
        return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
    }

    for (desc, actual_id, sp_id, min_v, max_v, sort_ord) in items {
        if let Err(e) = sqlx::query(
            "INSERT INTO setpoint_items (view_id, description, actual_tag_id, setpoint_tag_id, min_val, max_val, sort_order)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(setpoint_id)
        .bind(desc)
        .bind(actual_id)
        .bind(sp_id)
        .bind(min_v)
        .bind(max_v)
        .bind(sort_ord)
        .execute(&mut *tx)
        .await
        {
            return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
        }
    }

    if let Err(e) = tx.commit().await {
        return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
    }

    StatusCode::NO_CONTENT.into_response()
}

/// Delete a setpoint view and its associated items.
pub(super) async fn delete_setpoint_view(
    State(state): State<ApiState>,
    Path(setpoint_id): Path<i64>,
) -> Response {
    let res = sqlx::query("DELETE FROM setpoint_views WHERE id = ?")
        .bind(setpoint_id)
        .execute(&state.db.config_pool)
        .await;

    match res {
        Ok(r) if r.rows_affected() == 0 => (
            StatusCode::NOT_FOUND,
            format!("Setpoint-Seite mit id={} nicht gefunden.", setpoint_id),
        )
            .into_response(),
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Write a new setpoint value to the corresponding tag in the PLC.
pub(super) async fn write_setpoint_item(
    State(state): State<ApiState>,
    Extension(user): Extension<AuthUser>,
    Path(item_id): Path<i64>,
    Json(payload): Json<WriteSetpointRequest>,
) -> Response {
    if !payload.value.is_finite() {
        return (StatusCode::BAD_REQUEST, "Sollwert ist keine gültige Zahl.").into_response();
    }

    let item = match state.db.get_setpoint_item_by_id(item_id).await {
        Ok(Some(i)) => i,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                format!("Setpoint-Zeile mit id={} nicht gefunden.", item_id),
            )
                .into_response();
        }
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    if payload.value < item.min_val || payload.value > item.max_val {
        return (
            StatusCode::BAD_REQUEST,
            format!(
                "Sollwert {} liegt außerhalb des erlaubten Bereichs [{}, {}].",
                payload.value, item.min_val, item.max_val
            ),
        )
            .into_response();
    }

    let sp_tag = match state.db.get_tag_by_id(item.setpoint_tag_id).await {
        Ok(Some(t)) => t,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                format!("Soll-Tag mit id={} nicht gefunden.", item.setpoint_tag_id),
            )
                .into_response();
        }
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    if !sp_tag.writable {
        return (
            StatusCode::BAD_REQUEST,
            format!("Tag '{}' ist nicht zum Schreiben freigegeben.", sp_tag.name),
        )
            .into_response();
    }

    let required_role = sp_tag
        .min_write_role
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("operator");

    if !user.parsed_role().can_write_setpoint(Some(required_role)) {
        return (
            StatusCode::FORBIDDEN,
            format!(
                "Rolle '{}' darf '{}' nicht schreiben (mindestens '{}' erforderlich).",
                user.role, sp_tag.name, required_role
            ),
        )
            .into_response();
    }

    let plc = match state.db.get_plc_by_id(sp_tag.plc_id).await {
        Ok(Some(p)) => p,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                format!("Zugehörige SPS mit id={} nicht gefunden.", sp_tag.plc_id),
            )
                .into_response();
        }
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    state
        .db
        .record_pending_ui_setpoint_write(sp_tag.id, user.username.clone(), payload.value)
        .await;

    if let Err(err) = OpcUaWorker::write_tag_value(&plc, &sp_tag, payload.value).await {
        return (
            StatusCode::BAD_GATEWAY,
            format!("Schreiben in SPS fehlgeschlagen: {err}"),
        )
            .into_response();
    }

    Json(WriteSetpointResponse {
        item_id: item.id,
        setpoint_tag_id: sp_tag.id,
        value: payload.value,
    })
    .into_response()
}
