use super::{render_admin_page, with_live_notification_listener};
use axum::response::Html;

/// Liefert die Admin-Seite zur Parametrierung von Charts (`GET /admin/charts`).
pub(crate) async fn charts_admin_page() -> Html<String> {
    let main_html: &str = include_str!("../assets/charts_admin_page.html");
    let page_script: &str = include_str!("../assets/charts_admin_page.js");
    render_admin_page("Chart-Konfiguration", "charts", main_html, page_script)
}

/// Liefert die interaktive SVG-Chart-Ansicht unter `/chart/:chart_id`.
pub(crate) async fn chart_view_page() -> Html<String> {
    let html: &str = include_str!("../assets/chart_view_page.html");
    with_live_notification_listener(html.to_string())
}

/// Übersicht und Verlinkung aller konfigurierten Charts (`GET /chart/`).
pub(crate) async fn charts_overview_page() -> Html<String> {
    let html: &str = include_str!("../assets/charts_overview_page.html");
    with_live_notification_listener(html.to_string())
}
