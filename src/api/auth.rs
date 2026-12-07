/*
 * src/api/auth.rs setzt das Session-Cookie mit HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age=86400.
 * Die Middleware require_session_auth extrahiert den Cookie-Wert aus dem Cookie-Header,
 * validiert ihn gegen DatabaseManager::validate_session
 * und hängt den AuthUser per req.extensions_mut().insert(user) an den Request,
 * sodass nachfolgende Handler bei Bedarf direkt darauf zugreifen können.
 */

use super::ApiState;
use crate::db::SESSION_TTL_MS;
use axum::{
    extract::{Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};

/// Name des Session-Cookies.
const SESSION_COOKIE_NAME: &str = "opcua_logger_session";

/// Request-Payload für `POST /api/auth/login`.
#[derive(Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

/// JSON-Antwort bei erfolgreichem Login.
#[derive(Serialize)]
struct LoginResponse {
    id: i64,
    username: String,
    role: String,
}

/// Extrahiert den Wert eines benannten Cookies aus dem `Cookie`-Header.
fn extract_cookie<'a>(cookie_header: &'a str, name: &str) -> Option<&'a str> {
    cookie_header.split(';').find_map(|pair| {
        let (k, v) = pair.trim().split_once('=')?;
        if k == name && !v.is_empty() {
            Some(v)
        } else {
            None
        }
    })
}

/// Liest das Session-Token aus dem HTTP-`Cookie`-Header des Requests.
fn extract_session_token(req: &Request) -> Option<String> {
    let raw_header = req.headers().get(header::COOKIE)?.to_str().ok()?;
    extract_cookie(raw_header, SESSION_COOKIE_NAME).map(ToString::to_string)
}

/// Baut den `Set-Cookie`-Header-Wert für eine aktive Session.
fn build_session_cookie(token: &str) -> String {
    let max_age_secs = SESSION_TTL_MS / 1000;
    format!(
        "{SESSION_COOKIE_NAME}={token}; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age={max_age_secs}"
    )
}

/// Baut den `Set-Cookie`-Header-Wert zum sofortigen Löschen des Cookies beim Logout.
fn build_clear_cookie() -> String {
    format!("{SESSION_COOKIE_NAME}=; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=0")
}

/// Authentifiziert einen Benutzer (`POST /api/auth/login`) und setzt das `HttpOnly`-Session-Cookie.
pub(super) async fn login(
    State(state): State<ApiState>,
    Json(payload): Json<LoginRequest>,
) -> Response {
    let user = match state
        .db
        .authenticate_user(&payload.username, &payload.password)
        .await
    {
        Ok(Some(u)) => u,
        Ok(None) => {
            return (
                StatusCode::UNAUTHORIZED,
                "Ungültiger Benutzername oder falsches Passwort.",
            )
                .into_response();
        }
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    let token = match state.db.create_session(user.id).await {
        Ok(t) => t,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    let mut response = (
        StatusCode::OK,
        Json(LoginResponse {
            id: user.id,
            username: user.username,
            role: user.role,
        }),
    )
        .into_response();

    if let Ok(cookie_val) = HeaderValue::from_str(&build_session_cookie(&token)) {
        response
            .headers_mut()
            .insert(header::SET_COOKIE, cookie_val);
    }

    response
}

/// Beendet die aktive Session (`POST /api/auth/logout`) und löscht das Session-Cookie.
pub(super) async fn logout(State(state): State<ApiState>, req: Request) -> Response {
    if let Some(token) = extract_session_token(&req) {
        let _ = state.db.delete_session(&token).await;
    }

    let mut response = StatusCode::NO_CONTENT.into_response();
    if let Ok(cookie_val) = HeaderValue::from_str(&build_clear_cookie()) {
        response
            .headers_mut()
            .insert(header::SET_COOKIE, cookie_val);
    }
    response
}

/// Liefert den aktuell angemeldeten Benutzer (`GET /api/auth/me`).
pub(super) async fn me(
    axum::Extension(user): axum::Extension<crate::db::AuthUser>,
) -> impl IntoResponse {
    Json(user)
}

/// Axum-Middleware: Lässt nur Requests mit gültigem Session-Cookie passieren.
pub(super) async fn require_session_auth(
    State(state): State<ApiState>,
    mut req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let Some(token) = extract_session_token(&req) else {
        return Err(StatusCode::UNAUTHORIZED);
    };

    let user = state
        .db
        .validate_session(&token)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::UNAUTHORIZED)?;

    req.extensions_mut().insert(user);
    Ok(next.run(req).await)
}
