pub mod pages;
use axum::{
    extract::Path,
    http::{header, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Response},
};

pub(crate) use pages::{
    admin_overview_page, certs_admin_page, chart_view_page, charts_admin_page, dashboard_view_page,
    dashboards_admin_page, diagram_view_page, diagrams_admin_page, diagrams_overview_page,
    logs_page, plcs_admin_page, setpoint_view_page, setpoints_admin_page, tags_admin_page,
    users_admin_page,
};

#[derive(Clone, Copy)]
pub(crate) struct NavItem {
    pub href: &'static str,
    pub label: &'static str,
    pub key: &'static str,
}

pub(crate) const ADMIN_NAV_ITEMS: &[NavItem] = &[
    NavItem {
        href: "/admin",
        label: "Übersicht",
        key: "overview",
    },
    NavItem {
        href: "/admin/users",
        label: "Benutzer",
        key: "users",
    },
    NavItem {
        href: "/admin/certs",
        label: "Zertifikate",
        key: "certs",
    },
    NavItem {
        href: "/admin/plcs",
        label: "SPS-Konfiguration",
        key: "plcs",
    },
    NavItem {
        href: "/admin/tags",
        label: "Tags-Verwaltung",
        key: "tags",
    },
    NavItem {
        href: "/admin/dashboards",
        label: "Dashboards",
        key: "dashboards",
    },
    NavItem {
        href: "/admin/diagrams",
        label: "Schemata",
        key: "diagrams",
    },
    NavItem {
        href: "/admin/setpoints",
        label: "Sollwerte",
        key: "setpoints",
    },
    NavItem {
        href: "/admin/charts",
        label: "Charts",
        key: "charts",
    },
    NavItem {
        href: "/logs",
        label: "Alarme",
        key: "logs",
    },
];

pub(crate) const USER_NAV_ITEMS: &[NavItem] = &[
    NavItem {
        href: "/admin",
        label: "Übersicht",
        key: "overview",
    },
    NavItem {
        href: "/dashboard",
        label: "Dashboards",
        key: "dashboards",
    },
    NavItem {
        href: "/diagram",
        label: "Schemata",
        key: "diagrams",
    },
    NavItem {
        href: "/chart",
        label: "Charts",
        key: "charts",
    },
    NavItem {
        href: "/setpoint",
        label: "Sollwerte",
        key: "setpoints",
    },
    NavItem {
        href: "/logs",
        label: "Alarme",
        key: "logs",
    },
];

fn render_nav_links(nav_items: &[NavItem], active_nav: &str) -> String {
    let mut nav_links = String::new();
    for item in nav_items {
        let active_cls = if item.key == active_nav {
            " class=\"active\""
        } else {
            ""
        };
        nav_links.push_str(&format!(
            "<a href=\"{}\"{active_cls}>{}</a>",
            item.href, item.label
        ));
    }
    nav_links
}

fn brand_logo_svg() -> &'static str {
    r##"<a href="/"><svg id="kkt-logo" xmlns="http://www.w3.org/2000/svg" style="position:absolute; top:0.5rem; left:0.5rem; width:35px; background-color:white; border-radius: 1px; z-index: 1000;" viewBox="0 0 39 39">
      <line x1="0" y1="0" x2="0" y2="39" style="stroke:darkcyan;stroke-width:3"></line>
      <polygon points="10,2 10,17 25,2" style="fill:#00004d;"></polygon>
      <polygon points="10,22 10,37 25,37" style="fill:#00004d;"></polygon>
      <polygon points="20,19 37,2 37,37" style="fill:darkcyan;"></polygon>
    </svg></a>"##
}

fn notification_toast_html() -> &'static str {
    r##"<aside id="notificationToast" class="notification-toast" role="alert" aria-live="assertive">
      <a class="notification-toast-header" href="/logs">
        <strong id="notificationToastMessage"></strong>
        <button id="dismissNotificationToast" class="secondary small" type="button" aria-label="Benachrichtigung schließen">×</button>
      </a>
      <div id="notificationToastActionHint"></div>
    </aside>"##
}

fn stylesheet_link(href: &str) -> String {
    if href.is_empty() {
        String::new()
    } else {
        format!("<link rel=\"stylesheet\" href=\"{href}\" />")
    }
}

pub(crate) async fn static_asset(Path(asset_path): Path<String>) -> Response {
    let (content, content_type) = match asset_path.as_str() {
        "master.js" => (
            include_str!("../../assets/master.js"),
            "text/javascript; charset=utf-8",
        ),
        "base.css" => (
            include_str!("../../assets/base.css"),
            "text/css; charset=utf-8",
        ),
        "overview_pages.css" => (
            include_str!("../../assets/overview_pages.css"),
            "text/css; charset=utf-8",
        ),
        "chart_view_page.css" => (
            include_str!("../../assets/chart_view_page.css"),
            "text/css; charset=utf-8",
        ),
        "dashboard_view_page.css" => (
            include_str!("../../assets/dashboard_view_page.css"),
            "text/css; charset=utf-8",
        ),
        "setpoint_view_page.css" => (
            include_str!("../../assets/setpoint_view_page.css"),
            "text/css; charset=utf-8",
        ),
        "logs_page.css" => (
            include_str!("../../assets/logs_page.css"),
            "text/css; charset=utf-8",
        ),
        "diagram_view_page.css" => (
            include_str!("../../assets/diagram_view_page.css"),
            "text/css; charset=utf-8",
        ),
        "diagram_catalog.js" => (
            include_str!("../../assets/diagram_catalog.js"),
            "text/javascript; charset=utf-8",
        ),
        "diagram_runtime.js" => (
            include_str!("../../assets/diagram_runtime.js"),
            "text/javascript; charset=utf-8",
        ),
        "diagrams_admin_page.js" => (
            include_str!("../../assets/diagrams_admin_page.js"),
            "text/javascript; charset=utf-8",
        ),
        "diagrams_overview_page.js" => (
            include_str!("../../assets/diagrams_overview_page.js"),
            "text/javascript; charset=utf-8",
        ),
        "diagram_view_page.js" => (
            include_str!("../../assets/diagram_view_page.js"),
            "text/javascript; charset=utf-8",
        ),
        "magazin.svg" => (
            include_str!("../../assets/magazin.svg"),
            "image/svg+xml; charset=utf-8",
        ),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };

    let mut response = content.into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=300"),
    );
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

pub(crate) fn render_admin_page(
    page_title: &str,
    nav_items: &[NavItem],
    active_nav: &str,
    main_html: &str,
    page_css: &str,
    page_script: &str,
) -> Html<String> {
    let nav_links = render_nav_links(nav_items, active_nav);
    let page_css_link = stylesheet_link(page_css);
    let logo = brand_logo_svg();
    let toast_html = notification_toast_html();

    let html = format!(
        r##"<!doctype html>
<html lang="de">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{page_title} – Kreutzträger</title>
  <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
  <link rel="stylesheet" href="/assets/base.css" />
  {page_css_link}
</head>
<body class="admin-page">
  <div class="container">
    {logo}
    <nav class="topbar">{nav_links}</nav>
    <header>
      <div>
        <h1>{page_title}</h1>
        <div id="sessionInfo" class="muted">Nicht angemeldet</div>
      </div>
      <div class="actions">
        <button id="scroll-to-bottom" class="secondary" type="button">&darr; nach unten &#8681;</button>
        <button id="reloadWorkerBtn" class="secondary hidden" type="button">OPC-UA Reload</button>
        <button id="logoutBtn" class="secondary hidden" type="button">Abmelden</button>
      </div>
    </header>

    <div id="statusBox" class="status"></div>
    {toast_html}

    <section id="loginCard" class="card" style="max-width: 420px;">
      <h2>Anmeldung</h2>
      <form id="loginForm">
        <label for="loginUser">Benutzername</label>
        <input id="loginUser" name="username" required autocomplete="username" />
        <label for="loginPass">Passwort</label>
        <input id="loginPass" name="password" type="password" required autocomplete="current-password" />
        <button type="submit">Einloggen</button>
      </form>
    </section>

    <main id="appSection" class="hidden">
      {main_html}
    </main>
  </div>

  <script src="/assets/master.js"></script>
  <script>
    {page_script}
    checkSession();
  </script>
</body>
</html>"##
    );

    Html(html)
}

pub(crate) fn render_user_page(
    page_title: &str,
    nav_items: &[NavItem],
    active_nav: &str,
    main_html: &str,
    page_css: &str,
    page_script: &str,
) -> Html<String> {
    let nav_links = render_nav_links(nav_items, active_nav);
    let page_css_link = stylesheet_link(page_css);
    let logo = brand_logo_svg();
    let toast_html = notification_toast_html();

    let html = format!(
        r##"<!doctype html>
<html lang="de">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{page_title} – Kreutzträger</title>
  <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
  <link rel="stylesheet" href="/assets/base.css" />
  {page_css_link}
</head>
<body>
  <div class="wrap">
    {logo}
    <nav class="topbar">{nav_links}</nav>
    {toast_html}
    <main>
      {main_html}
    </main>
  </div>

  <script src="/assets/master.js"></script>
  <script>
    masterReady.then(() => {{
      {page_script}
      if (currentUser) refreshAlarmNavIndicator();
    }});
  </script>
</body>
</html>"##
    );

    Html(html)
}

pub(crate) async fn favicon_svg() -> Html<String> {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 39 39">
      <line x1="0" y1="0" x2="0" y2="39" style="stroke:darkcyan;stroke-width:3"></line>
      <polygon points="10,2 10,17 25,2" style="fill:#00004d;"></polygon>
      <polygon points="10,22 10,37 25,37" style="fill:#00004d;"></polygon>
      <polygon points="20,19 37,2 37,37" style="fill:darkcyan;"></polygon>
    </svg>"##;
    Html(svg.to_string())
}
