use super::{affect_result_to_response, ApiState, CreatedIdResponse};
use crate::{
    db::DatabaseManager,
    models::{LogCategory, TagConfig, UserRole, ValueKind},
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;

/// Request-Payload zum Anlegen eines neuen Tags unter einer SPS.
#[derive(Deserialize)]
pub struct CreateTagRequest {
    /// Name des Tags.
    pub name: String,
    /// OPC-UA-Node-ID.
    pub node_id: String,
    /// Optionaler logischer Datentyp (Default: `Real`).
    pub data_type: Option<ValueKind>,
    /// Optionale physikalische Einheit des Messwerts.
    pub unit: Option<String>,
    /// Optionaler Deadband-Schwellwert (Default: `0.1`).
    pub deadband: Option<f64>,
    /// Optionales Abtastintervall in Millisekunden (Default: `100`).
    pub sampling_interval_ms: Option<i64>,
    /// Werte in Datenbank speichern
    pub log_enabled: Option<bool>,
    /// Tag in der SPS beschreibbar (Default: `false`).
    pub writable: Option<bool>,
    /// Optionale strengere Mindestrolle zum Schreiben (`None` = `operator`, sonst `basic`/`admin`).
    pub min_write_role: Option<String>,
    /// Optionale Protokoll-Kategorie (`none`, `alarm_p1`, `alarm_p2`, `event`).
    pub log_category: Option<String>,
}

/// Request-Payload zum Aktualisieren eines bestehenden Tags.
#[derive(Deserialize)]
pub struct UpdateTagRequest {
    /// Neuer Name des Tags.
    pub name: String,
    /// Neue OPC-UA-Node-ID.
    pub node_id: String,
    /// Neuer logischer Datentyp.
    pub data_type: ValueKind,
    /// Optionale physikalische Einheit des Messwerts.
    pub unit: Option<String>,
    /// Optionaler Deadband-Schwellwert (Default: `0.1`).
    pub deadband: Option<f64>,
    /// Neues Abtastintervall in Millisekunden.
    pub sampling_interval_ms: i64,
    /// Werte in Datenbank speichern
    pub log_enabled: Option<bool>,
    /// Tag in der SPS beschreibbar.
    pub writable: Option<bool>,
    /// Optionale strengere Mindestrolle zum Schreiben (`None` = `operator`, sonst `basic`/`admin`).
    pub min_write_role: Option<String>,
    /// Optionale Protokoll-Kategorie (`none`, `alarm_p1`, `alarm_p2`, `event`).
    pub log_category: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct TagListQuery {
    #[serde(default)]
    pub log_only: bool,
}

/// Normalisiert eine optionale Einheit (`None` bei leerem oder reinem Whitespace-String).
fn normalize_unit(unit: Option<String>) -> Option<String> {
    unit.and_then(|s| {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

/// Normalisiert einen optionalen Deadband-Wert auf einen gültigen Schwellwert (`>= 0.0`).
fn normalize_deadband(deadband: Option<f64>) -> f64 {
    deadband
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(0.1)
}

/// Normalisiert ein Abtastintervall auf mindestens `10` Millisekunden.
fn normalize_sampling_interval(interval_ms: i64) -> i64 {
    interval_ms.max(10)
}

/// Normalisiert und validiert die optionale Mindestrolle für das Schreiben eines Tags.
/// `None` bedeutet Standard (`operator`).
fn normalize_min_write_role(role: Option<String>) -> Result<Option<String>, &'static str> {
    let Some(raw) = role else {
        return Ok(None);
    };
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed == "operator" {
        return Ok(None);
    }
    match UserRole::parse_strict(&trimmed) {
        Some(UserRole::Basic) => Ok(Some("basic".to_string())),
        Some(UserRole::Admin) => Ok(Some("admin".to_string())),
        Some(UserRole::Viewer) => Err("Viewer kann keine Schreibberechtigung erhalten."),
        Some(UserRole::Operator) => Ok(None),
        None => Err("Ungültige Mindestrolle. Erlaubt sind: 'basic', 'operator', 'admin'."),
    }
}

/// Normalisiert und validiert die Protokoll-Kategorie und prüft, dass Alarme/Ereignisse boolesch sind.
fn normalize_log_category(
    raw: Option<String>,
    data_type: ValueKind,
) -> Result<LogCategory, &'static str> {
    let cat = match raw {
        None => LogCategory::None,
        Some(s) => LogCategory::parse_strict(&s).ok_or(
            "Ungültige Protokoll-Kategorie. Erlaubt sind: 'none', 'alarm_p1', 'alarm_p2', 'event'.",
        )?,
    };

    if cat != LogCategory::None && data_type != ValueKind::Bool {
        return Err("Alarme und Ereignisse sind nur für Tags vom Datentyp 'bool' zulässig.");
    }

    Ok(cat)
}

/// Prüft, ob eine SPS mit `plc_id` existiert.
async fn ensure_plc_exists(db: &DatabaseManager, plc_id: i64) -> Result<bool, Response> {
    match sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM plcs WHERE id = ?")
        .bind(plc_id)
        .fetch_one(&db.config_pool)
        .await
    {
        Ok(count) => Ok(count > 0),
        Err(e) => Err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()),
    }
}

/// Listet alle Tags einer SPS auf (optional nur geloggte Tags via `?log_only=true`).
pub(super) async fn list_tags_for_plc(
    State(state): State<ApiState>,
    Path(plc_id): Path<i64>,
    Query(query): Query<TagListQuery>,
) -> Response {
    let res = if query.log_only {
        state.db.get_loggable_tags_for_plc(plc_id).await
    } else {
        state.db.get_tags_for_plc(plc_id).await
    };

    match res {
        Ok(tags) => Json::<Vec<TagConfig>>(tags).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Legt einen neuen Tag für eine existierende SPS an.
pub(super) async fn add_tag(
    State(state): State<ApiState>,
    Path(plc_id): Path<i64>,
    Json(payload): Json<CreateTagRequest>,
) -> Response {
    match ensure_plc_exists(&state.db, plc_id).await {
        Ok(true) => {}
        Ok(false) => {
            return (
                StatusCode::NOT_FOUND,
                format!("Zugehörige SPS mit id={} nicht gefunden.", plc_id),
            )
                .into_response();
        }
        Err(resp) => return resp,
    }

    let data_type = payload.data_type.unwrap_or(ValueKind::Real);
    let min_write_role = match normalize_min_write_role(payload.min_write_role) {
        Ok(r) => r,
        Err(msg) => return (StatusCode::BAD_REQUEST, msg).into_response(),
    };
    let log_category = match normalize_log_category(payload.log_category, data_type) {
        Ok(c) => c,
        Err(msg) => return (StatusCode::BAD_REQUEST, msg).into_response(),
    };

    let unit = normalize_unit(payload.unit);
    let deadband = normalize_deadband(payload.deadband);
    let sampling_interval =
        normalize_sampling_interval(payload.sampling_interval_ms.unwrap_or(100));
    let log_enabled = payload.log_enabled.unwrap_or(true);
    let writable = payload.writable.unwrap_or(false);

    let res = sqlx::query(
        "INSERT INTO tags (plc_id, name, node_id, data_type, unit, deadband, sampling_interval_ms, log_enabled, writable, min_write_role, log_category)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(plc_id)
    .bind(&payload.name)
    .bind(&payload.node_id)
    .bind(data_type)
    .bind(unit)
    .bind(deadband)
    .bind(sampling_interval)
    .bind(log_enabled)
    .bind(writable)
    .bind(min_write_role)
    .bind(log_category)
    .execute(&state.db.config_pool)
    .await;

    match res {
        Ok(result) => {
            state.trigger_reload();
            (
                StatusCode::CREATED,
                Json(CreatedIdResponse {
                    id: result.last_insert_rowid(),
                }),
            )
                .into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Aktualisiert die Konfiguration eines bestehenden Tags.
pub(super) async fn update_tag(
    State(state): State<ApiState>,
    Path(tag_id): Path<i64>,
    Json(payload): Json<UpdateTagRequest>,
) -> Response {
    let min_write_role = match normalize_min_write_role(payload.min_write_role) {
        Ok(r) => r,
        Err(msg) => return (StatusCode::BAD_REQUEST, msg).into_response(),
    };
    let log_category = match normalize_log_category(payload.log_category, payload.data_type) {
        Ok(c) => c,
        Err(msg) => return (StatusCode::BAD_REQUEST, msg).into_response(),
    };

    let unit = normalize_unit(payload.unit);
    let deadband = normalize_deadband(payload.deadband);
    let sampling_interval = normalize_sampling_interval(payload.sampling_interval_ms);
    let log_enabled = payload.log_enabled.unwrap_or(true);
    let writable = payload.writable.unwrap_or(false);

    let res = sqlx::query(
        "UPDATE tags
         SET name = ?, node_id = ?, data_type = ?, unit = ?, deadband = ?, sampling_interval_ms = ?, log_enabled = ?, writable = ?, min_write_role = ?, log_category = ?
         WHERE id = ?",
    )
    .bind(&payload.name)
    .bind(&payload.node_id)
    .bind(payload.data_type)
    .bind(unit)
    .bind(deadband)
    .bind(sampling_interval)
    .bind(log_enabled)
    .bind(writable)
    .bind(min_write_role)
    .bind(log_category)
    .bind(tag_id)
    .execute(&state.db.config_pool)
    .await;

    affect_result_to_response(
        res,
        format!("Tag mit id={} nicht gefunden.", tag_id),
        &state,
    )
}

/// Löscht einen Tag anhand seiner ID.
pub(super) async fn delete_tag(State(state): State<ApiState>, Path(tag_id): Path<i64>) -> Response {
    let res = sqlx::query("DELETE FROM tags WHERE id = ?")
        .bind(tag_id)
        .execute(&state.db.config_pool)
        .await;

    affect_result_to_response(
        res,
        format!("Tag mit id={} nicht gefunden.", tag_id),
        &state,
    )
}
