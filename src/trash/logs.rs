use super::render_admin_page;
use axum::response::Html;

/// Liefert die Protokoll-/Alarmseite mit den Tabs:
/// - Aktuelle Alarme (inkl. Quittierung)
/// - Historische Alarme (inkl. Ereignisse & Kategoriefilter)
/// - Sollwertänderungen
pub(crate) async fn logs_page() -> Html<String> {
    let main_html: &str = include_str!("../assets/logs_page.html");
    let page_script: &str = include_str!("../assets/logs_page.js");
    render_admin_page("Protokoll & Alarme", "logs", main_html, page_script)
}
