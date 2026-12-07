use super::{affect_result_to_response, ApiState, CreatedIdResponse};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;

/// Request-Payload zum Anlegen einer neuen SPS.
#[derive(Deserialize)]
pub struct CreatePlcRequest {
    /// Name der SPS.
    pub name: String,
    /// OPC-UA-Endpoint-URL.
    pub endpoint_url: String,
    /// OPC-UA-Security-Policy.
    pub security_policy: String,
    /// OPC-UA-Message-Mode.
    pub message_mode: String,
    /// Optionaler Benutzername.
    pub username: Option<String>,
    /// Optionales Passwort.
    pub password: Option<String>,
}

/// Request-Payload zum Aktualisieren einer bestehenden SPS.
#[derive(Deserialize)]
pub struct UpdatePlcRequest {
    /// Neuer Name der SPS.
    pub name: String,
    /// Neue OPC-UA-Endpoint-URL.
    pub endpoint_url: String,
    /// Neue OPC-UA-Security-Policy.
    pub security_policy: String,
    /// Neuer OPC-UA-Message-Mode.
    pub message_mode: String,
    /// Optionaler Benutzername.
    pub username: Option<String>,
    /// Optionales Passwort.
    pub password: Option<String>,
}

/// Listet alle konfigurierten SPSen auf.
pub(super) async fn list_plcs(State(state): State<ApiState>) -> impl IntoResponse {
    match state.db.get_all_plcs().await {
        Ok(plcs) => Json(plcs).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Legt eine neue SPS an und triggert einen Reload.
pub(super) async fn add_plc(
    State(state): State<ApiState>,
    Json(payload): Json<CreatePlcRequest>,
) -> Response {
    let res = sqlx::query(
        "INSERT INTO plcs (name, endpoint_url, security_policy, message_mode, username, password)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&payload.name)
    .bind(&payload.endpoint_url)
    .bind(&payload.security_policy)
    .bind(&payload.message_mode)
    .bind(&payload.username)
    .bind(&payload.password)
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

/// Aktualisiert eine bestehende SPS.
pub(super) async fn update_plc(
    State(state): State<ApiState>,
    Path(plc_id): Path<i64>,
    Json(payload): Json<UpdatePlcRequest>,
) -> Response {
    let res = sqlx::query(
        "UPDATE plcs
         SET name = ?, endpoint_url = ?, security_policy = ?, message_mode = ?, username = ?, password = ?
         WHERE id = ?",
    )
    .bind(&payload.name)
    .bind(&payload.endpoint_url)
    .bind(&payload.security_policy)
    .bind(&payload.message_mode)
    .bind(&payload.username)
    .bind(&payload.password)
    .bind(plc_id)
    .execute(&state.db.config_pool)
    .await;

    affect_result_to_response(
        res,
        format!("SPS mit id={} nicht gefunden.", plc_id),
        &state,
    )
}

/// Löscht eine SPS samt zugehöriger Tags (via `ON DELETE CASCADE`).
pub(super) async fn delete_plc(State(state): State<ApiState>, Path(plc_id): Path<i64>) -> Response {
    let res = sqlx::query("DELETE FROM plcs WHERE id = ?")
        .bind(plc_id)
        .execute(&state.db.config_pool)
        .await;

    affect_result_to_response(
        res,
        format!("SPS mit id={} nicht gefunden.", plc_id),
        &state,
    )
}
