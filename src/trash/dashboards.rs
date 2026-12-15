use super::{render_admin_page, with_live_notification_listener};
use axum::response::Html;

/// Admin-Seite zur Parametrierung von Grid-Dashboards (`GET /admin/dashboards`).
pub(crate) async fn dashboards_admin_page() -> Html<String> {
    let main_html = include_str!("../assets/dashboards_admin_page.html");
    let page_script = include_str!("../assets/dashboards_admin_page.js");
    render_admin_page(
        "Dashboard-Konfiguration",
        "dashboards",
        main_html,
        page_script,
    )
}

/// Grid-Dashboard-Ansicht mit Gauges und Session-/Dashboard-gebundener Subscription (`GET /dashboard/:dashboard_id`).
pub(crate) async fn dashboard_view_page() -> Html<String> {
    let html = include_str!("../assets/dashboard_view_page.html");
    with_live_notification_listener(html.to_string())
}

/// Übersicht und Verlinkung aller konfigurierten Dashboards (`GET /dashboard/`).
pub(crate) async fn dashboards_overview_page() -> Html<String> {
    let html = include_str!("../assets/dashboards_overview_page.html");
    with_live_notification_listener(html.to_string())    
}
