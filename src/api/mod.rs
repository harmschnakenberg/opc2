mod auth;
mod browse;
pub mod certs;
pub mod charts;
pub mod dashboards;
pub mod diagrams;
pub mod history;
mod logs;
mod notifications;
mod plcs;
pub mod setpoints;
mod tags;
mod users;

use crate::db::DatabaseManager;
use crate::notifications::NotificationStore;
use crate::ui::pages::{
    charts_overview_page, dashboards_overview_page, home_page, setpoints_overview_page,
};
use std::path::PathBuf;

use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::{from_fn_with_state, Next},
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
    /// Pfad zum öffentlichen TLS-Zertifikat (PEM) für HTTPS/Browser-Trust.
    pub tls_cert_path: PathBuf,
}

impl ApiState {
    /// Erhöht die Reload-Generation und benachrichtigt den Supervisor.
    pub(super) fn trigger_reload(&self) -> u64 {
        self.db.invalidate_active_alarm_cache();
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

async fn require_admin_role(State(state): State<ApiState>, req: Request, next: Next) -> Response {
    require_roles(state, &["admin"], req, next).await
}

async fn require_operator_or_admin_role(
    State(state): State<ApiState>,
    req: Request,
    next: Next,
) -> Response {
    require_roles(state, &["admin", "operator"], req, next).await
}

/// Erstellt den Axum-Router mit Login-Route, rollengeschützten API-Endpunkten und UI-Routen.
pub fn create_router(state: ApiState) -> Router {
    let read_routes = Router::new()
        .route("/api/auth/me", get(auth::me))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/password", put(users::change_own_password))
        .route("/api/plcs", get(plcs::list_plcs))
        .route("/api/plcs/:plc_id/tags", get(tags::list_tags_for_plc))
        .route("/api/plcs/:plc_id/browse", get(browse::browse_plc_nodes))
        .route("/api/tags/history", get(history::get_multi_tag_history))
        .route("/api/tags/:tag_id/history", get(history::get_tag_history))
        .route("/api/diagrams", get(diagrams::list_diagrams))
        .route("/api/diagrams/:diagram_id", get(diagrams::get_diagram))
        .route(
            "/api/diagrams/:diagram_id/alarm-badges",
            get(diagrams::get_diagram_alarm_badges),
        )
        .route("/api/charts", get(charts::list_charts))
        .route("/api/charts/:chart_id", get(charts::get_chart))
        .route("/api/dashboards", get(dashboards::list_dashboards))
        .route(
            "/api/dashboards/:dashboard_id",
            get(dashboards::get_dashboard),
        )
        .route(
            "/api/dashboards/:dashboard_id/lease",
            post(dashboards::heartbeat_dashboard_lease).delete(dashboards::release_dashboard_lease),
        )
        .route("/api/setpoints", get(setpoints::list_setpoints))
        .route(
            "/api/setpoints/:setpoint_id",
            get(setpoints::get_setpoint_detail),
        )
        .route(
            "/api/setpoints/items/:item_id/write",
            post(setpoints::write_setpoint_item),
        )
        .route("/api/live-values", get(dashboards::get_live_values))
        .route("/api/notifications", get(notifications::list_notifications))
        .route(
            "/api/notifications/stream",
            get(notifications::stream_notifications),
        )
        .route("/api/logs/alarms/active", get(logs::get_active_alarms))
        .route("/api/logs/alarms/history", get(logs::get_alarm_history))
        .route("/api/logs/events", get(logs::get_event_logs))
        .route("/api/logs/setpoints", get(logs::get_setpoint_change_logs))
        .route("/api/logs/alarms/ack", post(logs::acknowledge_alarms))
        .route_layer(from_fn_with_state(
            state.clone(),
            auth::require_session_auth,
        ));

    // Nur "admin" darf SPSen, Tags, Setpoint-Seiten, Zertifikate und Benutzerverwaltung ändern/löschen
    let admin_write_routes = Router::new()
        .route("/api/plcs", post(plcs::add_plc))
        .route(
            "/api/plcs/:plc_id",
            put(plcs::update_plc).delete(plcs::delete_plc),
        )
        .route("/api/plcs/:plc_id/tags", post(tags::add_tag))
        .route(
            "/api/tags/:tag_id",
            put(tags::update_tag).delete(tags::delete_tag),
        )
        .route("/api/diagrams", post(diagrams::create_diagram))
        .route(
            "/api/diagrams/:diagram_id",
            put(diagrams::update_diagram).delete(diagrams::delete_diagram),
        )
        .route("/api/setpoints", post(setpoints::create_setpoint_view))
        .route(
            "/api/setpoints/:setpoint_id",
            put(setpoints::update_setpoint_view).delete(setpoints::delete_setpoint_view),
        )
        .route("/api/certs/client", get(certs::download_client_cert))
        .route("/api/certs/server", post(certs::upload_server_cert))
        .route("/api/certs/rejected", get(certs::list_rejected_certs))
        .route(
            "/api/certs/rejected/:file_name/trust",
            post(certs::trust_rejected_cert),
        )
        .route("/api/certs/tls/info", get(certs::get_tls_cert_info))
        .route("/api/certs/tls/download", get(certs::download_tls_cert))
        .route(
            "/api/users",
            get(users::list_users).post(users::create_user),
        )
        .route(
            "/api/users/:user_id",
            axum::routing::delete(users::delete_user),
        )
        .route("/api/reload", post(manual_reload))
        .route_layer(from_fn_with_state(state.clone(), require_admin_role));

    // "admin" und "operator" dürfen Charts und Dashboards ändern/löschen
    let operator_write_routes = Router::new()
        .route("/api/charts", post(charts::create_chart))
        .route(
            "/api/charts/:chart_id",
            put(charts::update_chart).delete(charts::delete_chart),
        )
        .route("/api/dashboards", post(dashboards::create_dashboard))
        .route(
            "/api/dashboards/:dashboard_id",
            put(dashboards::update_dashboard).delete(dashboards::delete_dashboard),
        )
        .route_layer(from_fn_with_state(
            state.clone(),
            require_operator_or_admin_role,
        ));

    let page_routes = Router::new()
        .route("/admin", get(crate::ui::admin_overview_page))
        .route("/admin/users", get(crate::ui::users_admin_page))
        .route("/admin/certs", get(crate::ui::certs_admin_page))
        .route("/admin/plcs", get(crate::ui::plcs_admin_page))
        .route("/admin/tags", get(crate::ui::tags_admin_page))
        .route("/diagram", get(crate::ui::diagrams_overview_page))
        .route("/diagram/:diagram_id", get(crate::ui::diagram_view_page))
        .route("/admin/diagrams", get(crate::ui::diagrams_admin_page))
        .route("/chart", get(charts_overview_page))
        .route("/dashboard", get(dashboards_overview_page))
        .route("/setpoint", get(setpoints_overview_page))
        .route("/chart/:chart_id", get(crate::ui::chart_view_page))
        .route(
            "/dashboard/:dashboard_id",
            get(crate::ui::dashboard_view_page),
        )
        .route("/setpoint/:setpoint_id", get(crate::ui::setpoint_view_page))
        .route("/admin/charts", get(crate::ui::charts_admin_page))
        .route("/admin/dashboards", get(crate::ui::dashboards_admin_page))
        .route("/admin/setpoints", get(crate::ui::setpoints_admin_page))
        .route("/", get(home_page))
        .route("/assets/*asset_path", get(crate::ui::static_asset))
        .route("/favicon.svg", get(crate::ui::favicon_svg));

    Router::new()
        .route("/api/auth/login", post(auth::login))
        .route("/logs", get(crate::ui::logs_page))
        .merge(read_routes)
        .merge(admin_write_routes)
        .merge(operator_write_routes)
        .merge(page_routes)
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

async fn require_roles(
    state: ApiState,
    allowed_roles: &'static [&'static str],
    mut req: Request,
    next: Next,
) -> Response {
    match auth::resolve_current_user(&state, req.headers()).await {
        Ok(user) => {
            let role = user.role.trim().to_ascii_lowercase();
            if allowed_roles.iter().any(|r| *r == role) {
                req.extensions_mut().insert(user);
                next.run(req).await
            } else {
                (
                    StatusCode::FORBIDDEN,
                    format!("Aktion erfordert eine der Rollen: {:?}", allowed_roles),
                )
                    .into_response()
            }
        }
        Err(resp) => resp,
    }
}
