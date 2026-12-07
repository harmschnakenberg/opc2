use super::{affect_result_to_response, ApiState, CreatedIdResponse};
use crate::models::ChartConfig;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct UpsertChartRequest {
    pub title: String,
    /// Liste der Tag-IDs (z. B. `[1, 2, 3]`).
    pub tag_ids: Vec<i64>,
    /// Standard-Zeitfenster in Stunden (z. B. `8` oder `24`).
    pub default_range_hours: Option<i64>,
}

fn normalize_range_hours(hours: Option<i64>) -> i64 {
    hours.unwrap_or(8).clamp(1, 24 * 90)
}

fn serialize_tag_ids(ids: &[i64]) -> Result<String, Response> {
    let clean: Vec<i64> = ids.iter().copied().filter(|&id| id > 0).take(12).collect();
    if clean.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "Mindestens eine gültige Tag-ID muss angegeben werden.",
        )
            .into_response());
    }

    serde_json::to_string(&clean)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response())
}

pub(super) async fn list_charts(State(state): State<ApiState>) -> Response {
    match state.db.get_all_charts().await {
        Ok(charts) => Json::<Vec<ChartConfig>>(charts).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

pub(super) async fn get_chart(
    State(state): State<ApiState>,
    Path(chart_id): Path<i64>,
) -> Response {
    match state.db.get_chart_by_id(chart_id).await {
        Ok(Some(chart)) => Json(chart).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            format!("Chart mit id={} nicht gefunden.", chart_id),
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

pub(super) async fn create_chart(
    State(state): State<ApiState>,
    Json(payload): Json<UpsertChartRequest>,
) -> Response {
    let title = payload.title.trim();
    if title.is_empty() {
        return (StatusCode::BAD_REQUEST, "Chart-Titel darf nicht leer sein.").into_response();
    }

    let tag_ids_json = match serialize_tag_ids(&payload.tag_ids) {
        Ok(s) => s,
        Err(resp) => return resp,
    };
    let range_hours = normalize_range_hours(payload.default_range_hours);

    let res = sqlx::query(
        "INSERT INTO charts (title, tag_ids_json, default_range_hours) VALUES (?, ?, ?)",
    )
    .bind(title)
    .bind(tag_ids_json)
    .bind(range_hours)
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

pub(super) async fn update_chart(
    State(state): State<ApiState>,
    Path(chart_id): Path<i64>,
    Json(payload): Json<UpsertChartRequest>,
) -> Response {
    let title = payload.title.trim();
    if title.is_empty() {
        return (StatusCode::BAD_REQUEST, "Chart-Titel darf nicht leer sein.").into_response();
    }

    let tag_ids_json = match serialize_tag_ids(&payload.tag_ids) {
        Ok(s) => s,
        Err(resp) => return resp,
    };
    let range_hours = normalize_range_hours(payload.default_range_hours);

    let res = sqlx::query(
        "UPDATE charts SET title = ?, tag_ids_json = ?, default_range_hours = ? WHERE id = ?",
    )
    .bind(title)
    .bind(tag_ids_json)
    .bind(range_hours)
    .bind(chart_id)
    .execute(&state.db.config_pool)
    .await;

    affect_result_to_response(
        res,
        format!("Chart mit id={} nicht gefunden.", chart_id),
        &state,
    )
}

pub(super) async fn delete_chart(
    State(state): State<ApiState>,
    Path(chart_id): Path<i64>,
) -> Response {
    let res = sqlx::query("DELETE FROM charts WHERE id = ?")
        .bind(chart_id)
        .execute(&state.db.config_pool)
        .await;

    affect_result_to_response(
        res,
        format!("Chart mit id={} nicht gefunden.", chart_id),
        &state,
    )
}
