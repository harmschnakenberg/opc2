use super::{render_admin_page, render_user_page, ADMIN_NAV_ITEMS, USER_NAV_ITEMS};
use axum::response::Html;

const OVERVIEW_CSS: &str = "/assets/overview_pages.css";
const CHART_VIEW_CSS: &str = "/assets/chart_view_page.css";
const DASHBOARD_VIEW_CSS: &str = "/assets/dashboard_view_page.css";
const SETPOINT_VIEW_CSS: &str = "/assets/setpoint_view_page.css";
const LOGS_PAGE_CSS: &str = "/assets/logs_page.css";
const DIAGRAM_VIEW_CSS: &str = "/assets/diagram_view_page.css";

const DIAGRAMS_OVERVIEW_JS: &str = include_str!("../../assets/diagrams_overview_page.js");
const DIAGRAM_CATALOG_JS: &str = include_str!("../../assets/diagram_catalog.js");
const DIAGRAM_RUNTIME_JS: &str = include_str!("../../assets/diagram_runtime.js");
const DIAGRAM_VIEW_JS: &str = include_str!("../../assets/diagram_view_page.js");
const DIAGRAMS_ADMIN_JS: &str = include_str!("../../assets/diagrams_admin_page.js");
const CHART_VIEW_JS: &str = include_str!("../../assets/chart_view_page.js");
const CHARTS_OVERVIEW_JS: &str = include_str!("../../assets/charts_overview_page.js");
const DASHBOARD_VIEW_JS: &str = include_str!("../../assets/dashboard_view_page.js");
const DASHBOARDS_OVERVIEW_JS: &str = include_str!("../../assets/dashboards_overview_page.js");
const SETPOINT_VIEW_JS: &str = include_str!("../../assets/setpoint_view_page.js");
const SETPOINTS_OVERVIEW_JS: &str = include_str!("../../assets/setpoints_overview_page.js");
const LOGS_PAGE_JS: &str = include_str!("../../assets/logs_page.js");

/// Liefert die Start-/Übersichtsseite für den Admin-Bereich (`GET /admin`).
pub(crate) async fn admin_overview_page() -> Html<String> {
    render_admin_page(
        "Übersicht",
        ADMIN_NAV_ITEMS,
        "overview",
        include_str!("../../assets/admin_overview_page.html"),
        "",
        include_str!("../../assets/admin_overview_page.js"),
    )
}

/// Liefert die HTML-Seite zur Benutzerverwaltung (`GET /admin/users`).
pub(crate) async fn users_admin_page() -> Html<String> {
    render_admin_page(
        "Benutzerverwaltung",
        ADMIN_NAV_ITEMS,
        "users",
        include_str!("../../assets/users_admin_page.html"),
        "",
        include_str!("../../assets/users_admin_page.js"),
    )
}

/// Liefert die HTML-Seite zur Verwaltung der OPC-UA- und TLS-Zertifikate (`GET /admin/certs`).
pub(crate) async fn certs_admin_page() -> Html<String> {
    render_admin_page(
        "Zertifikatsverwaltung",
        ADMIN_NAV_ITEMS,
        "certs",
        include_str!("../../assets/certs_admin_page.html"),
        "",
        include_str!("../../assets/certs_admin_page.js"),
    )
}

/// Liefert die HTML-Seite zur Verwaltung der SPS-Verbindungen (`GET /admin/plcs`).
pub(crate) async fn plcs_admin_page() -> Html<String> {
    render_admin_page(
        "SPS-Konfiguration",
        ADMIN_NAV_ITEMS,
        "plcs",
        include_str!("../../assets/plcs_admin_page.html"),
        "",
        include_str!("../../assets/plcs_admin_page.js"),
    )
}

/// Liefert die HTML-Seite zur Verwaltung der OPC-UA-Tags inkl. Baum-Browser (`GET /admin/tags`).
pub(crate) async fn tags_admin_page() -> Html<String> {
    render_admin_page(
        "Tags-Verwaltung",
        ADMIN_NAV_ITEMS,
        "tags",
        include_str!("../../assets/tags_admin_page.html"),
        "",
        include_str!("../../assets/tags_admin_page.js"),
    )
}

/// Admin-Seite zur Parametrierung von Charts (`GET /admin/charts`).
pub(crate) async fn charts_admin_page() -> Html<String> {
    render_admin_page(
        "Chart-Konfiguration",
        ADMIN_NAV_ITEMS,
        "charts",
        include_str!("../../assets/charts_admin_page.html"),
        "",
        include_str!("../../assets/charts_admin_page.js"),
    )
}

/// Admin-Seite zur Parametrierung von Grid-Dashboards (`GET /admin/dashboards`).
pub(crate) async fn dashboards_admin_page() -> Html<String> {
    render_admin_page(
        "Dashboard-Konfiguration",
        ADMIN_NAV_ITEMS,
        "dashboards",
        include_str!("../../assets/dashboards_admin_page.html"),
        "",
        include_str!("../../assets/dashboards_admin_page.js"),
    )
}

/// Admin-Seite zur Parametrierung von Sollwert-Seiten (`GET /admin/setpoints`).
pub(crate) async fn setpoints_admin_page() -> Html<String> {
    render_admin_page(
        "Sollwert-Konfiguration",
        ADMIN_NAV_ITEMS,
        "setpoints",
        include_str!("../../assets/setpoints_admin_page.html"),
        "",
        include_str!("../../assets/setpoints_admin_page.js"),
    )
}

/// Liefert die interaktive SVG-Chart-Ansicht unter `/chart/:chart_id`.
pub(crate) async fn chart_view_page() -> Html<String> {
    render_user_page(
        "Chart-Ansicht",
        USER_NAV_ITEMS,
        "charts",
        include_str!("../../assets/chart_view_page.html"),
        CHART_VIEW_CSS,
        CHART_VIEW_JS,
    )
}

/// Übersicht und Verlinkung aller konfigurierten Charts (`GET /chart`).
pub(crate) async fn charts_overview_page() -> Html<String> {
    render_user_page(
        "Charts – Übersicht",
        USER_NAV_ITEMS,
        "charts",
        include_str!("../../assets/charts_overview_page.html"),
        OVERVIEW_CSS,
        CHARTS_OVERVIEW_JS,
    )
}

/// Grid-Dashboard-Ansicht (`GET /dashboard/:dashboard_id`).
pub(crate) async fn dashboard_view_page() -> Html<String> {
    render_user_page(
        "Dashboard-Ansicht",
        USER_NAV_ITEMS,
        "dashboards",
        include_str!("../../assets/dashboard_view_page.html"),
        DASHBOARD_VIEW_CSS,
        DASHBOARD_VIEW_JS,
    )
}

/// Übersicht aller konfigurierten Dashboards (`GET /dashboard`).
pub(crate) async fn dashboards_overview_page() -> Html<String> {
    render_user_page(
        "Dashboards – Übersicht",
        USER_NAV_ITEMS,
        "dashboards",
        include_str!("../../assets/dashboards_overview_page.html"),
        OVERVIEW_CSS,
        DASHBOARDS_OVERVIEW_JS,
    )
}

/// Sollwert-Ansicht (`GET /setpoint/:setpoint_id`).
pub(crate) async fn setpoint_view_page() -> Html<String> {
    render_user_page(
        "Sollwert-Ansicht",
        USER_NAV_ITEMS,
        "setpoints",
        include_str!("../../assets/setpoint_view_page.html"),
        SETPOINT_VIEW_CSS,
        SETPOINT_VIEW_JS,
    )
}

/// Übersicht aller konfigurierten Sollwert-Seiten (`GET /setpoint`).
pub(crate) async fn setpoints_overview_page() -> Html<String> {
    render_user_page(
        "Sollwerte – Übersicht",
        USER_NAV_ITEMS,
        "setpoints",
        include_str!("../../assets/setpoints_overview_page.html"),
        OVERVIEW_CSS,
        SETPOINTS_OVERVIEW_JS,
    )
}

/// Liefert die Protokoll-/Alarmseite (`GET /logs`).
pub(crate) async fn logs_page() -> Html<String> {
    render_user_page(
        "Protokoll & Alarme",
        USER_NAV_ITEMS,
        "logs",
        include_str!("../../assets/logs_page.html"),
        LOGS_PAGE_CSS,
        LOGS_PAGE_JS,
    )
}

/// Admin-Seite zur Parametrierung von R&I-Schemata (`GET /admin/diagrams`).
pub(crate) async fn diagrams_admin_page() -> Html<String> {
    let mut script = String::with_capacity(DIAGRAM_CATALOG_JS.len() + DIAGRAMS_ADMIN_JS.len() + 2);
    script.push_str(DIAGRAM_CATALOG_JS);
    script.push('\n');
    script.push_str(DIAGRAMS_ADMIN_JS);

    render_admin_page(
        "R&I-Schema-Konfiguration",
        ADMIN_NAV_ITEMS,
        "diagrams",
        include_str!("../../assets/diagrams_admin_page.html"),
        DIAGRAM_VIEW_CSS,
        &script,
    )
}

/// Übersicht aller parametrierten R&I-Schemata (`GET /diagram`).
pub(crate) async fn diagrams_overview_page() -> Html<String> {
    render_user_page(
        "Schemata – Übersicht",
        USER_NAV_ITEMS,
        "diagrams",
        include_str!("../../assets/diagrams_overview_page.html"),
        OVERVIEW_CSS,
        DIAGRAMS_OVERVIEW_JS,
    )
}

/// Animierte R&I-Schema-Ansicht (`GET /diagram/:diagram_id`).
pub(crate) async fn diagram_view_page() -> Html<String> {
    let mut script = String::with_capacity(
        DIAGRAM_CATALOG_JS.len() + DIAGRAM_RUNTIME_JS.len() + DIAGRAM_VIEW_JS.len() + 4,
    );
    script.push_str(DIAGRAM_CATALOG_JS);
    script.push('\n');
    script.push_str(DIAGRAM_RUNTIME_JS);
    script.push('\n');
    script.push_str(DIAGRAM_VIEW_JS);

    render_user_page(
        "R&I-Schema",
        USER_NAV_ITEMS,
        "diagrams",
        include_str!("../../assets/diagram_view_page.html"),
        DIAGRAM_VIEW_CSS,
        &script,
    )
}

/// Lande Seite als Übersicht
pub(crate) async fn home_page() -> Html<String> {
    render_user_page("Übersicht", USER_NAV_ITEMS, "", "", "", "")
}
