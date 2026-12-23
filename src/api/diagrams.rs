use super::{ApiState, CreatedIdResponse};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct DiagramSummary {
    pub id: i64,
    pub title: String,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct DiagramDetail {
    pub id: i64,
    pub title: String,
    pub schema_json: String,
    pub updated_at_ms: i64,
}

#[derive(Debug, Deserialize)]
pub struct UpsertDiagramRequest {
    pub title: String,
    pub schema_json: Value,
}

#[derive(Debug, Deserialize)]
pub struct AlarmBadgeQuery {
    pub tag_ids: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AlarmBadgeState {
    pub tag_id: i64,
    pub category: String,
    pub state: &'static str, // "active_unacked" | "active_acked"
    pub updated_at_ms: i64,
}

#[derive(Debug, Serialize)]
pub struct DiagramAlarmBadgesResponse {
    pub diagram_id: i64,
    pub badges: Vec<AlarmBadgeState>,
}

fn normalize_schema_json(schema: &Value) -> Result<String, &'static str> {
    let Some(obj) = schema.as_object() else {
        return Err("schema_json muss ein JSON-Objekt sein.");
    };
    let mut map = obj.clone();
    map.entry("viewport".to_string())
        .or_insert_with(|| json!({ "width": 1920, "height": 1080, "grid_size": 10 }));
    map.entry("nodes".to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    map.entry("pipes".to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    map.entry("badges".to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    serde_json::to_string(&Value::Object(map))
        .map_err(|_| "schema_json konnte nicht serialisiert werden.")
}

pub(super) async fn list_diagrams(State(state): State<ApiState>) -> Response {
    match sqlx::query_as::<_, DiagramSummary>(
        "SELECT id, title, updated_at_ms FROM diagrams ORDER BY id ASC",
    )
    .fetch_all(&state.db.config_pool)
    .await
    {
        Ok(rows) => Json(rows).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

pub(super) async fn get_diagram(
    State(state): State<ApiState>,
    Path(diagram_id): Path<i64>,
) -> Response {
    match sqlx::query_as::<_, DiagramDetail>(
        "SELECT id, title, schema_json, updated_at_ms FROM diagrams WHERE id = ?",
    )
    .bind(diagram_id)
    .fetch_optional(&state.db.config_pool)
    .await
    {
        Ok(Some(row)) => Json(row).into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, "Diagramm nicht gefunden.").into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

pub(super) async fn create_diagram(
    State(state): State<ApiState>,
    Json(payload): Json<UpsertDiagramRequest>,
) -> Response {
    let title = payload.title.trim();
    if title.is_empty() {
        return (StatusCode::BAD_REQUEST, "Titel darf nicht leer sein.").into_response();
    }
    let schema_str = match normalize_schema_json(&payload.schema_json) {
        Ok(s) => s,
        Err(msg) => return (StatusCode::BAD_REQUEST, msg).into_response(),
    };
    let now_ms = Utc::now().timestamp_millis();

    match sqlx::query("INSERT INTO diagrams (title, schema_json, updated_at_ms) VALUES (?, ?, ?)")
        .bind(title)
        .bind(schema_str)
        .bind(now_ms)
        .execute(&state.db.config_pool)
        .await
    {
        Ok(r) => (
            StatusCode::CREATED,
            Json(CreatedIdResponse {
                id: r.last_insert_rowid(),
            }),
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

pub(super) async fn update_diagram(
    State(state): State<ApiState>,
    Path(diagram_id): Path<i64>,
    Json(payload): Json<UpsertDiagramRequest>,
) -> Response {
    let title = payload.title.trim();
    if title.is_empty() {
        return (StatusCode::BAD_REQUEST, "Titel darf nicht leer sein.").into_response();
    }
    let schema_str = match normalize_schema_json(&payload.schema_json) {
        Ok(s) => s,
        Err(msg) => return (StatusCode::BAD_REQUEST, msg).into_response(),
    };
    let now_ms = Utc::now().timestamp_millis();

    let res = sqlx::query(
        "UPDATE diagrams SET title = ?, schema_json = ?, updated_at_ms = ? WHERE id = ?",
    )
    .bind(title)
    .bind(schema_str)
    .bind(now_ms)
    .bind(diagram_id)
    .execute(&state.db.config_pool)
    .await;

    super::affect_result_to_response(res, "Diagramm nicht gefunden.".to_string(), &state)
}

pub(super) async fn delete_diagram(
    State(state): State<ApiState>,
    Path(diagram_id): Path<i64>,
) -> Response {
    let res = sqlx::query("DELETE FROM diagrams WHERE id = ?")
        .bind(diagram_id)
        .execute(&state.db.config_pool)
        .await;

    super::affect_result_to_response(res, "Diagramm nicht gefunden.".to_string(), &state)
}

pub(super) async fn get_diagram_alarm_badges(
    State(state): State<ApiState>,
    Path(diagram_id): Path<i64>,
    Query(query): Query<AlarmBadgeQuery>,
) -> Response {
    let requested_ids: Option<HashSet<i64>> = query.tag_ids.map(|raw| {
        raw.split(',')
            .filter_map(|s| s.trim().parse::<i64>().ok())
            .collect()
    });

    let active_alarms = match state.db.query_active_alarms(None, None).await {
        Ok(list) => list,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    let history = match state
        .db
        .query_alarm_event_logs(
            &["alarm_p1", "alarm_p2"],
            Some(&["came", "went", "ack"]),
            None,
            None,
            None,
        )
        .await
    {
        Ok(list) => list,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    let mut latest_came_ms: HashMap<i64, i64> = HashMap::new();
    let mut latest_ack_ms: HashMap<i64, i64> = HashMap::new();
    for entry in history {
        match entry.event_type.as_str() {
            "came" => {
                latest_came_ms
                    .entry(entry.tag_id)
                    .and_modify(|ts| *ts = (*ts).max(entry.timestamp_ms))
                    .or_insert(entry.timestamp_ms);
            }
            "ack" => {
                latest_ack_ms
                    .entry(entry.tag_id)
                    .and_modify(|ts| *ts = (*ts).max(entry.timestamp_ms))
                    .or_insert(entry.timestamp_ms);
            }
            _ => {}
        }
    }

    let mut badges = Vec::new();
    for alarm in active_alarms {
        if let Some(ref filter) = requested_ids {
            if !filter.contains(&alarm.tag_id) {
                continue;
            }
        }
        let came_ts = alarm.came_timestamp_ms;
        let ack_ts = alarm.ack_timestamp_ms.unwrap_or(0);
        let is_acked = alarm.acknowledged || ack_ts >= came_ts;
        badges.push(AlarmBadgeState {
            tag_id: alarm.tag_id,
            category: alarm.category,
            state: if is_acked {
                "active_acked"
            } else {
                "active_unacked"
            },
            updated_at_ms: came_ts.max(ack_ts).max(alarm.last_timestamp_ms),
        });
    }

    Json(DiagramAlarmBadgesResponse { diagram_id, badges }).into_response()
}
