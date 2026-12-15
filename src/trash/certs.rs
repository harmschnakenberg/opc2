use super::render_admin_page;
use axum::response::Html;

/// Liefert die HTML-Seite zur Verwaltung der OPC-UA-Zertifikate (`GET /admin/certs`).
pub(crate) async fn certs_admin_page() -> Html<String> {
    let main_html: &str = include_str!("../assets/certs_admin_page.html");
    let page_script: &str = include_str!("../assets/certs_admin_page.js");
    render_admin_page("Zertifikatsverwaltung", "certs", main_html, page_script)
}
