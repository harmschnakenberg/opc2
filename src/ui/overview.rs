use super::render_admin_page;
use axum::response::Html;

/// Liefert die Start-/Übersichtsseite für den Admin-Bereich (`GET /admin`).
pub(crate) async fn admin_overview_page() -> Html<String> {
    let main_html: &str = include_str!("../assets/admin_overview_page.html");
    let page_script: &str = include_str!("../assets/admin_overview_page.js");
    render_admin_page("Übersicht", "overview", main_html, page_script)
}
