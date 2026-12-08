use super::{affect_result_to_response, ApiState, CreatedIdResponse};
use crate::models::{DashboardConfig, LiveTagValue};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const LEASE_TTL_MS: i64 = 20_000;

#[derive(Deserialize)]
pub struct UpsertDashboardRequest {
    pub title: String,
    /// JSON-Array der Widgets, z. B. `[{"id":"w1","title":"Druck","type":"gauge","tag_id":1,"min":0,"max":10,"unit":"bar","col":1,"row":1,"col_span":1,"row_span":1}]`
    pub widgets: Value,
}

#[derive(Deserialize)]
pub struct DashboardLeaseRequest {
    pub lease_id: String,
}

#[derive(Deserialize)]
pub struct LiveValuesQuery {
    pub tag_ids: String,
}

#[derive(Serialize)]
struct LeaseResponse {
    ok: bool,
    expires_in_ms: i64,
}

fn extract_tag_ids_from_widgets_json(widgets_json: &str) -> Vec<i64> {
    let Ok(val) = serde_json::from_str::<Value>(widgets_json) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    if let Some(arr) = val.as_array() {
        for item in arr {
            for field in ["tag_id", "low_tag_id", "high_tag_id"] {
                if let Some(id) = item.get(field).and_then(|v| v.as_i64()) {
                    if id > 0 && !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
        }
    }
    ids
}

pub(super) async fn list_dashboards(State(state): State<ApiState>) -> Response {
    match state.db.get_all_dashboards().await {
        Ok(list) => Json::<Vec<DashboardConfig>>(list).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

pub(super) async fn get_dashboard(
    State(state): State<ApiState>,
    Path(dashboard_id): Path<i64>,
) -> Response {
    match state.db.get_dashboard_by_id(dashboard_id).await {
        Ok(Some(d)) => Json(d).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            format!("Dashboard mit id={} nicht gefunden.", dashboard_id),
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

pub(super) async fn create_dashboard(
    State(state): State<ApiState>,
    Json(payload): Json<UpsertDashboardRequest>,
) -> Response {
    let title = payload.title.trim();
    if title.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            "Dashboard-Titel darf nicht leer sein.",
        )
            .into_response();
    }
    if !payload.widgets.is_array() {
        return (StatusCode::BAD_REQUEST, "widgets muss ein JSON-Array sein.").into_response();
    }

    let widgets_json = match serde_json::to_string(&payload.widgets) {
        Ok(s) => s,
        Err(e) => return (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    };

    let res = sqlx::query("INSERT INTO dashboards (title, widgets_json) VALUES (?, ?)")
        .bind(title)
        .bind(widgets_json)
        .execute(&state.db.config_pool)
        .await;

    match res {
        Ok(result) => (
            StatusCode::CREATED,
            Json(CreatedIdResponse {
                id: result.last_insert_rowid(),
            }),
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

pub(super) async fn update_dashboard(
    State(state): State<ApiState>,
    Path(dashboard_id): Path<i64>,
    Json(payload): Json<UpsertDashboardRequest>,
) -> Response {
    let title = payload.title.trim();
    if title.is_empty() || !payload.widgets.is_array() {
        return (
            StatusCode::BAD_REQUEST,
            "Ungültiger Titel oder widgets ist kein Array.",
        )
            .into_response();
    }

    let widgets_json = match serde_json::to_string(&payload.widgets) {
        Ok(s) => s,
        Err(e) => return (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    };

    let res = sqlx::query("UPDATE dashboards SET title = ?, widgets_json = ? WHERE id = ?")
        .bind(title)
        .bind(widgets_json)
        .bind(dashboard_id)
        .execute(&state.db.config_pool)
        .await;

    affect_result_to_response(
        res,
        format!("Dashboard mit id={} nicht gefunden.", dashboard_id),
        &state,
    )
}

pub(super) async fn delete_dashboard(
    State(state): State<ApiState>,
    Path(dashboard_id): Path<i64>,
) -> Response {
    let res = sqlx::query("DELETE FROM dashboards WHERE id = ?")
        .bind(dashboard_id)
        .execute(&state.db.config_pool)
        .await;

    affect_result_to_response(
        res,
        format!("Dashboard mit id={} nicht gefunden.", dashboard_id),
        &state,
    )
}

pub(super) async fn heartbeat_dashboard_lease(
    State(state): State<ApiState>,
    Path(dashboard_id): Path<i64>,
    Json(payload): Json<DashboardLeaseRequest>,
) -> Response {
    let Some(dash) = state
        .db
        .get_dashboard_by_id(dashboard_id)
        .await
        .ok()
        .flatten()
    else {
        return (StatusCode::NOT_FOUND, "Dashboard nicht gefunden.").into_response();
    };

    let tag_ids = extract_tag_ids_from_widgets_json(&dash.widgets_json);
    let key = format!("{dashboard_id}:{}", payload.lease_id.trim());
    let changed = state
        .db
        .upsert_dashboard_lease(key, tag_ids, LEASE_TTL_MS)
        .await;

    if changed {
        state.trigger_reload();
    }

    Json(LeaseResponse {
        ok: true,
        expires_in_ms: LEASE_TTL_MS,
    })
    .into_response()
}

pub(super) async fn release_dashboard_lease(
    State(state): State<ApiState>,
    Path(dashboard_id): Path<i64>,
    Query(query): Query<DashboardLeaseRequest>,
) -> Response {
    let key = format!("{dashboard_id}:{}", query.lease_id.trim());
    let changed = state.db.remove_dashboard_lease(&key).await;
    if changed {
        state.trigger_reload();
    }
    StatusCode::NO_CONTENT.into_response()
}

pub(super) async fn get_live_values(
    State(state): State<ApiState>,
    Query(query): Query<LiveValuesQuery>,
) -> Response {
    let ids: Vec<i64> = query
        .tag_ids
        .split(',')
        .filter_map(|s| s.trim().parse::<i64>().ok())
        .filter(|&id| id > 0)
        .collect();

    let vals: Vec<LiveTagValue> = state.db.get_live_values(&ids).await;
    Json(vals).into_response()
}
