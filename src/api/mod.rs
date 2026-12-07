mod auth;
mod browse;
pub mod certs;
mod charts;
mod dashboards;
mod history;
mod notifications;
mod plcs;
mod tags;
mod users;

use crate::db::DatabaseManager;
use crate::notifications::NotificationStore;

use axum::{
    http::StatusCode,
    middleware::from_fn_with_state,
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde::Serialize;
use std::sync::Arc;
use tokio::sync::watch;

/// Gemeinsamer Zustand aller Axum-Handler.
#[derive(Clone)]
pub struct ApiState {
    /// Datenbank-Manager für Konfiguration und Messdaten.
    pub db: Arc<DatabaseManager>,
    /// Store für System- und Zertifikatsbenachrichtigungen.
    pub notifications: Arc<NotificationStore>,
    /// Sender für Konfigurations-Reload-Signale an den OPC-UA-Supervisor.
    pub reload_tx: watch::Sender<u64>,
}

impl ApiState {
    /// Erhöht die Reload-Generation und benachrichtigt den Supervisor.
    pub(super) fn trigger_reload(&self) -> u64 {
        let mut next_gen = 0;
        self.reload_tx.send_modify(|generation| {
            *generation += 1;
            next_gen = *generation;
        });
        next_gen
    }
}

/// JSON-Antwort mit der neu erzeugten Datenbank-ID.
#[derive(Serialize)]
pub(super) struct CreatedIdResponse {
    pub id: i64,
}

/// JSON-Antwort nach Auslösen eines Konfigurations-Reloads.
#[derive(Serialize)]
struct ReloadResponse {
    status: &'static str,
    generation: u64,
}

/// Wandelt ein `sqlx`-Ergebnis für `UPDATE`/`DELETE` in eine einheitliche HTTP-Antwort um.
pub(super) fn affect_result_to_response(
    res: Result<sqlx::sqlite::SqliteQueryResult, sqlx::Error>,
    not_found_msg: String,
    state: &ApiState,
) -> Response {
    match res {
        Ok(result) if result.rows_affected() == 0 => {
            (StatusCode::NOT_FOUND, not_found_msg).into_response()
        }
        Ok(_) => {
            state.trigger_reload();
            StatusCode::NO_CONTENT.into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Erstellt den Axum-Router mit öffentlicher Login-Route und geschützten API-Endpunkten.
pub fn create_router(state: ApiState) -> Router {
    let protected_routes = Router::new()
        .route(
            "/api/dashboards",
            get(dashboards::list_dashboards).post(dashboards::create_dashboard),
        )
        .route(
            "/api/dashboards/:dashboard_id",
            get(dashboards::get_dashboard)
                .put(dashboards::update_dashboard)
                .delete(dashboards::delete_dashboard),
        )
        .route(
            "/api/dashboards/:dashboard_id/lease",
            post(dashboards::heartbeat_dashboard_lease).delete(dashboards::release_dashboard_lease),
        )
        .route("/api/live-values", get(dashboards::get_live_values))
        .route("/api/plcs", get(plcs::list_plcs).post(plcs::add_plc))
        .route(
            "/api/plcs/:plc_id",
            put(plcs::update_plc).delete(plcs::delete_plc),
        )
        .route(
            "/api/plcs/:plc_id/tags",
            get(tags::list_tags_for_plc).post(tags::add_tag),
        )
        .route("/api/plcs/:plc_id/browse", get(browse::browse_plc_nodes))
        .route("/api/tags/history", get(history::get_multi_tag_history))
        .route(
            "/api/tags/:tag_id",
            put(tags::update_tag).delete(tags::delete_tag),
        )
        .route("/api/tags/:tag_id/history", get(history::get_tag_history))
        .route(
            "/api/charts",
            get(charts::list_charts).post(charts::create_chart),
        )
        .route(
            "/api/charts/:chart_id",
            get(charts::get_chart)
                .put(charts::update_chart)
                .delete(charts::delete_chart),
        )
        .route("/api/notifications", get(notifications::list_notifications))
        .route(
            "/api/notifications/stream",
            get(notifications::stream_notifications),
        )
        .route("/api/certs/client", get(certs::download_client_cert))
        .route("/api/certs/server", post(certs::upload_server_cert))
        .route("/api/certs/rejected", get(certs::list_rejected_certs))
        .route(
            "/api/certs/rejected/:file_name/trust",
            post(certs::trust_rejected_cert),
        )
        .route("/api/auth/me", get(auth::me))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/password", put(users::change_own_password))
        .route(
            "/api/users",
            get(users::list_users).post(users::create_user),
        )
        .route(
            "/api/users/:user_id",
            axum::routing::delete(users::delete_user),
        )
        .route("/api/reload", post(manual_reload))
        .route_layer(from_fn_with_state(
            state.clone(),
            auth::require_session_auth,
        ));

    Router::new()
        .route("/admin", get(crate::ui::admin_overview_page))
        .route("/admin/users", get(crate::ui::users_admin_page))
        .route("/admin/certs", get(crate::ui::certs_admin_page))
        .route("/admin/plcs", get(crate::ui::plcs_admin_page))
        .route("/admin/tags", get(crate::ui::tags_admin_page))
        .route("/chart/:chart_id", get(crate::ui::chart_view_page))
        .route("/admin/charts", get(crate::ui::charts_admin_page))
        .route(
            "/dashboard/:dashboard_id",
            get(crate::ui::dashboard_view_page),
        )
        .route("/admin/dashboards", get(crate::ui::dashboards_admin_page))
        .route("/api/auth/login", post(auth::login))
        .merge(protected_routes)
        .with_state(state)
}
/// Löst manuell einen entprellten Reload der OPC-UA-Worker aus.
async fn manual_reload(
    axum::extract::State(state): axum::extract::State<ApiState>,
) -> impl IntoResponse {
    let generation = state.trigger_reload();
    (
        StatusCode::ACCEPTED,
        Json(ReloadResponse {
            status: "reload_scheduled",
            generation,
        }),
    )
}
