use super::{ApiState, CreatedIdResponse};
use crate::{db::AuthUser, models::UserRole};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::Deserialize;

/// Request-Payload zum Anlegen eines neuen Benutzers (`POST /api/users`).
#[derive(Deserialize)]
pub struct CreateUserRequest {
    pub username: String,
    pub password: String,
    #[serde(default = "default_role")]
    pub role: String,
}

/// Request-Payload zum Ändern des eigenen Passworts (`PUT /api/auth/password`).
#[derive(Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

fn default_role() -> String {
    "viewer".to_string()
}

/// Prüft, ob der aktuelle Benutzer Admin-Rechte besitzt.
fn ensure_admin(user: &AuthUser) -> Result<(), Response> {
    if user.parsed_role() != UserRole::Admin {
        return Err((
            StatusCode::FORBIDDEN,
            "Admin-Berechtigung für diese Aktion erforderlich.",
        )
            .into_response());
    }
    Ok(())
}

/// Validiert erlaubte Rollennamen.
fn normalize_role(role: &str) -> Result<&'static str, &'static str> {
    match UserRole::parse_strict(role) {
        Some(UserRole::Admin) => Ok("admin"),
        Some(UserRole::Operator) => Ok("operator"),
        Some(UserRole::Basic) => Ok("basic"),
        Some(UserRole::Viewer) => Ok("viewer"),
        None => Err("Ungültige Rolle. Erlaubt sind: 'admin', 'operator', 'basic', 'viewer'."),
    }
}

/// Listet alle Benutzer auf (`GET /api/users`).
pub(super) async fn list_users(
    State(state): State<ApiState>,
    Extension(current_user): Extension<AuthUser>,
) -> Response {
    if let Err(resp) = ensure_admin(&current_user) {
        return resp;
    }

    match state.db.list_users().await {
        Ok(users) => Json(users).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Legt einen neuen Benutzer an (`POST /api/users`).
pub(super) async fn create_user(
    State(state): State<ApiState>,
    Extension(current_user): Extension<AuthUser>,
    Json(payload): Json<CreateUserRequest>,
) -> Response {
    if let Err(resp) = ensure_admin(&current_user) {
        return resp;
    }

    let role = match normalize_role(&payload.role) {
        Ok(r) => r,
        Err(msg) => return (StatusCode::BAD_REQUEST, msg).into_response(),
    };

    match state
        .db
        .create_user(&payload.username, &payload.password, role)
        .await
    {
        Ok(id) => (StatusCode::CREATED, Json(CreatedIdResponse { id })).into_response(),
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("UNIQUE constraint failed") {
                (StatusCode::CONFLICT, "Benutzername existiert bereits.").into_response()
            } else {
                (StatusCode::BAD_REQUEST, msg).into_response()
            }
        }
    }
}

/// Löscht einen Benutzer anhand seiner ID (`DELETE /api/users/:user_id`).
pub(super) async fn delete_user(
    State(state): State<ApiState>,
    Extension(current_user): Extension<AuthUser>,
    Path(user_id): Path<i64>,
) -> Response {
    if let Err(resp) = ensure_admin(&current_user) {
        return resp;
    }

    if current_user.id == user_id {
        return (
            StatusCode::BAD_REQUEST,
            "Der aktuell angemeldete Benutzer kann sich nicht selbst löschen.",
        )
            .into_response();
    }

    match state.db.delete_user(user_id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            format!("Benutzer mit id={} nicht gefunden.", user_id),
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Ändert das Passwort des aktuell angemeldeten Benutzers (`PUT /api/auth/password`).
pub(super) async fn change_own_password(
    State(state): State<ApiState>,
    Extension(current_user): Extension<AuthUser>,
    Json(payload): Json<ChangePasswordRequest>,
) -> Response {
    match state
        .db
        .change_user_password(
            current_user.id,
            &payload.current_password,
            &payload.new_password,
        )
        .await
    {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => (
            StatusCode::UNAUTHORIZED,
            "Aktuelles Passwort ist nicht korrekt.",
        )
            .into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    }
}
