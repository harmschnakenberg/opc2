use super::{render_admin_page, with_live_notification_listener, with_page_css, with_page_script};
use axum::response::Html;

const BASE_CSS: &str = include_str!("../../assets/base.css");
const OVERVIEW_CSS: &str = include_str!("../../assets/overview_pages.css");
const CHART_VIEW_CSS: &str = include_str!("../../assets/chart_view_page.css");
const DASHBOARD_VIEW_CSS: &str = include_str!("../../assets/dashboard_view_page.css");
const SETPOINT_VIEW_CSS: &str = include_str!("../../assets/setpoint_view_page.css");
const LOGS_PAGE_CSS: &str = include_str!("../../assets/logs_page.css");

const CHART_VIEW_JS: &str = include_str!("../../assets/chart_view_page.js");
const CHARTS_OVERVIEW_JS: &str = include_str!("../../assets/charts_overview_page.js");
const DASHBOARD_VIEW_JS: &str = include_str!("../../assets/dashboard_view_page.js");
const DASHBOARDS_OVERVIEW_JS: &str = include_str!("../../assets/dashboards_overview_page.js");
const SETPOINT_VIEW_JS: &str = include_str!("../../assets/setpoint_view_page.js");
const SETPOINTS_OVERVIEW_JS: &str = include_str!("../../assets/setpoints_overview_page.js");

/// Liefert die HTML-Seite zur Verwaltung der OPC-UA-Zertifikate (`GET /admin/certs`).
pub(crate) async fn certs_admin_page() -> Html<String> {
    let main_html: &str = include_str!("../../assets/certs_admin_page.html");
    let page_script: &str = include_str!("../../assets/certs_admin_page.js");
    render_admin_page("Zertifikatsverwaltung", "certs", main_html, page_script, "")
}

/// Liefert die Admin-Seite zur Parametrierung von Charts (`GET /admin/charts`).
pub(crate) async fn charts_admin_page() -> Html<String> {
    let main_html: &str = include_str!("../../assets/charts_admin_page.html");
    let page_script: &str = include_str!("../../assets/charts_admin_page.js");
    render_admin_page("Chart-Konfiguration", "charts", main_html, page_script, "")
}

/// Liefert die interaktive SVG-Chart-Ansicht unter `/chart/:chart_id`.
pub(crate) async fn chart_view_page() -> Html<String> {
    let html: &str = include_str!("../../assets/chart_view_page.html");
    let styled = with_page_css(html.to_string(), &[BASE_CSS, CHART_VIEW_CSS]);
    let scripted = with_page_script(styled, CHART_VIEW_JS);
    with_live_notification_listener(scripted)
}

/// Übersicht und Verlinkung aller konfigurierten Charts (`GET /chart/`).
pub(crate) async fn charts_overview_page() -> Html<String> {
    let html: &str = include_str!("../../assets/charts_overview_page.html");
    let styled = with_page_css(html.to_string(), &[BASE_CSS, OVERVIEW_CSS]);
    let scripted = with_page_script(styled, CHARTS_OVERVIEW_JS);
    with_live_notification_listener(scripted)
}

/// Admin-Seite zur Parametrierung von Grid-Dashboards (`GET /admin/dashboards`).
pub(crate) async fn dashboards_admin_page() -> Html<String> {
    let main_html = include_str!("../../assets/dashboards_admin_page.html");
    let page_script = include_str!("../../assets/dashboards_admin_page.js");
    render_admin_page(
        "Dashboard-Konfiguration",
        "dashboards",
        main_html,
        page_script,
        "",
    )
}

/// Grid-Dashboard-Ansicht mit Gauges und Session-/Dashboard-gebundener Subscription (`GET /dashboard/:dashboard_id`).
pub(crate) async fn dashboard_view_page() -> Html<String> {
    let html = include_str!("../../assets/dashboard_view_page.html");
    let styled = with_page_css(html.to_string(), &[BASE_CSS, DASHBOARD_VIEW_CSS]);
    let scripted = with_page_script(styled, DASHBOARD_VIEW_JS);
    with_live_notification_listener(scripted)
}

/// Übersicht und Verlinkung aller konfigurierten Dashboards (`GET /dashboard/`).
pub(crate) async fn dashboards_overview_page() -> Html<String> {
    let html = include_str!("../../assets/dashboards_overview_page.html");
    let styled = with_page_css(html.to_string(), &[BASE_CSS, OVERVIEW_CSS]);
    let scripted = with_page_script(styled, DASHBOARDS_OVERVIEW_JS);
    with_live_notification_listener(scripted)
}

/// Liefert die Protokoll-/Alarmseite mit den Tabs:
/// - Aktuelle Alarme (inkl. Quittierung)
/// - Historische Alarme (inkl. Ereignisse & Kategoriefilter)
/// - Sollwertänderungen
pub(crate) async fn logs_page() -> Html<String> {
    let main_html: &str = include_str!("../../assets/logs_page.html");
    let page_script: &str = include_str!("../../assets/logs_page.js");
    render_admin_page(
        "Protokoll & Alarme",
        "logs",
        main_html,
        page_script,
        LOGS_PAGE_CSS,
    )
}

/// Liefert die Start-/Übersichtsseite für den Admin-Bereich (`GET /admin`).
pub(crate) async fn admin_overview_page() -> Html<String> {
    let main_html: &str = include_str!("../../assets/admin_overview_page.html");
    let page_script: &str = include_str!("../../assets/admin_overview_page.js");
    render_admin_page("Übersicht", "overview", main_html, page_script, "")
}

/// Liefert die HTML-Seite zur Verwaltung der SPS-Verbindungen (`GET /admin/plcs`).
pub(crate) async fn plcs_admin_page() -> Html<String> {
    let main_html: &str = include_str!("../../assets/plcs_admin_page.html");
    let page_script: &str = include_str!("../../assets/plcs_admin_page.js");
    render_admin_page("SPS-Konfiguration", "plcs", main_html, page_script, "")
}

/// Admin-Seite zur Parametrierung von Sollwert-Seiten (`GET /admin/setpoints`).
pub(crate) async fn setpoints_admin_page() -> Html<String> {
    let main_html: &str = include_str!("../../assets/setpoints_admin_page.html");
    let page_script: &str = include_str!("../../assets/setpoints_admin_page.js");

    render_admin_page(
        "Sollwert-Konfiguration",
        "setpoints",
        main_html,
        page_script,
        "",
    )
}

/// Sollwert-Ansicht (`/setpoint/:setpoint_id`) mit Beschreibung, Ist-Wert und editierbarem Sollwert.
pub(crate) async fn setpoint_view_page() -> Html<String> {
    let html: &str = include_str!("../../assets/setpoint_view_page.html");
    let styled = with_page_css(html.to_string(), &[BASE_CSS, SETPOINT_VIEW_CSS]);
    let scripted = with_page_script(styled, SETPOINT_VIEW_JS);
    with_live_notification_listener(scripted)
}

/// Übersicht aller konfigurierten Sollwert-Seiten (`GET /setpoint`).
pub(crate) async fn setpoints_overview_page() -> Html<String> {
    let html: &str = include_str!("../../assets/setpoints_overview_page.html");
    let styled = with_page_css(html.to_string(), &[BASE_CSS, OVERVIEW_CSS]);
    let scripted = with_page_script(styled, SETPOINTS_OVERVIEW_JS);
    with_live_notification_listener(scripted)
}

/// Liefert die HTML-Seite zur Verwaltung der OPC-UA-Tags inkl. Baum-Browser (`GET /admin/tags`).
pub(crate) async fn tags_admin_page() -> Html<String> {
    let main_html: &str = include_str!("../../assets/tags_admin_page.html");
    let page_script: &str = include_str!("../../assets/tags_admin_page.js");
    render_admin_page("Tags-Verwaltung", "tags", main_html, page_script, "")
}

/// Liefert die HTML-Weboberfläche zur Benutzerverwaltung (`GET /admin/users`).
pub(crate) async fn users_admin_page() -> Html<String> {
    let main_html: &str = include_str!("../../assets/users_admin_page.html");
    let page_script: &str = include_str!("../../assets/users_admin_page.js");
    render_admin_page("Benutzerverwaltung", "users", main_html, page_script, "")
}
