use super::{affect_result_to_response, ApiState, CreatedIdResponse};
//use crate::models::PlcConfig;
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
    pub security_policy: Option<String>,
    /// OPC-UA-Message-Mode.
    pub message_mode: Option<String>,
    /// Optionaler Benutzername.
    pub username: Option<String>,
    /// Optionales Passwort.
    pub password: Option<String>,
    /// Optionaler Pfad zum Benutzerzertifikat.
    pub user_cert_path: Option<String>,
    /// Optionaler Pfad zum privaten Benutzerschlüssel.
    pub user_private_key_path: Option<String>,
}

/// Request-Payload zum Aktualisieren einer bestehenden SPS.
#[derive(Deserialize)]
pub struct UpdatePlcRequest {
    /// Neuer Name der SPS.
    pub name: String,
    /// Neue OPC-UA-Endpoint-URL.
    pub endpoint_url: String,
    /// Neue OPC-UA-Security-Policy.
    pub security_policy: Option<String>,
    /// Neuer OPC-UA-Message-Mode.
    pub message_mode: Option<String>,
    /// Optionaler Benutzername.
    pub username: Option<String>,
    /// Optionales Passwort.
    pub password: Option<String>,
    /// Optionaler Pfad zum Benutzerzertifikat.
    pub user_cert_path: Option<String>,
    /// Optionaler Pfad zum privaten Benutzerschlüssel.
    pub user_private_key_path: Option<String>,
}

fn normalize_opt_str(val: Option<String>) -> Option<String> {
    val.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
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
    let security_policy =
        normalize_opt_str(payload.security_policy).unwrap_or_else(|| "Basic256Sha256".to_string());
    let message_mode =
        normalize_opt_str(payload.message_mode).unwrap_or_else(|| "SignAndEncrypt".to_string());
    let username = normalize_opt_str(payload.username);
    let password = payload.password.filter(|s| !s.is_empty());
    let user_cert_path = normalize_opt_str(payload.user_cert_path);
    let user_private_key_path = normalize_opt_str(payload.user_private_key_path);

    let res = sqlx::query(
        "INSERT INTO plcs
         (name, endpoint_url, security_policy, message_mode, username, password, user_cert_path, user_private_key_path)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(payload.name.trim())
    .bind(payload.endpoint_url.trim())
    .bind(security_policy)
    .bind(message_mode)
    .bind(username)
    .bind(password)
    .bind(user_cert_path)
    .bind(user_private_key_path)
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
    let security_policy = payload
        .security_policy
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Basic256Sha256".to_string());
    let message_mode = payload
        .message_mode
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "SignAndEncrypt".to_string());
    let username = normalize_opt_str(payload.username);
    let password = payload.password.filter(|s| !s.is_empty());
    let user_cert_path = normalize_opt_str(payload.user_cert_path);
    let user_private_key_path = normalize_opt_str(payload.user_private_key_path);

    let res = sqlx::query(
        "UPDATE plcs
         SET name = ?,
             endpoint_url = ?,
             security_policy = ?,
             message_mode = ?,
             username = ?,
             password = COALESCE(?, password),
             user_cert_path = ?,
             user_private_key_path = ?
         WHERE id = ?",
    )
    .bind(payload.name.trim())
    .bind(payload.endpoint_url.trim())
    .bind(security_policy)
    .bind(message_mode)
    .bind(username)
    .bind(password)
    .bind(user_cert_path)
    .bind(user_private_key_path)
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
