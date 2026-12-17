pub mod pages;
use axum::response::Html;

pub(crate) use pages::{
    admin_overview_page, certs_admin_page, chart_view_page, charts_admin_page, dashboard_view_page,
    dashboards_admin_page, logs_page, plcs_admin_page, setpoint_view_page, setpoints_admin_page,
    tags_admin_page, users_admin_page,
};

pub(crate) fn render_admin_page(
    page_title: &str,
    active_nav: &str,
    main_html: &str,
    page_script: &str,
) -> Html<String> {
    let nav_items = [
        ("/admin", "Übersicht", "overview"),
        ("/admin/users", "Benutzer", "users"),
        ("/admin/certs", "Zertifikate", "certs"),
        ("/admin/plcs", "SPS-Konfiguration", "plcs"),
        ("/admin/tags", "Tags-Verwaltung", "tags"),
        ("/admin/dashboards", "Dashboards", "dashboards"),
        ("/admin/setpoints", "Sollwerte", "setpoints"),
        ("/admin/charts", "Charts", "charts"),
        ("/logs", "Alarme", "logs"),
    ];

    let mut nav_links = String::new();
    for (href, label, key) in nav_items {
        let active_cls = if key == active_nav {
            " class=\"active\""
        } else {
            ""
        };
        nav_links.push_str(&format!("<a href=\"{href}\"{active_cls}>{label}</a>"));
    }

    let css: &str = include_str!("../../assets/render_admin_page.css");
    let super_js: &str = include_str!("../../assets/render_admin_page.js");
    let html = format!(
        r##"<!-- html --><!doctype html>
<html lang="de">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{page_title} – Kreutzträger</title>
  <link rel="icon" type="image/svg+xml" href="/favicon.svg" />  
  <style>{css}</style>
</head>
<body>
  <div class="container">
    <svg id="kkt-logo" xmlns="http://www.w3.org/2000/svg" style="position:absolute; top:0.5rem; left:0.5rem; width:35px; background-color:white; border-radius: 1px; z-index: 1000;" viewBox="0 0 39 39">
      <line x1="0" y1="0" x2="0" y2="39" style="stroke:darkcyan;stroke-width:3"></line>
      <polygon points="10,2 10,17 25,2" style="fill:#00004d;"></polygon>
      <polygon points="10,22 10,37 25,37" style="fill:#00004d;"></polygon>
      <polygon points="20,19 37,2 37,37" style="fill:darkcyan;"></polygon>
    </svg>

    <nav class="topbar">{nav_links}</nav>
    <header>
      <div>
        <h1>{page_title}</h1>
        <div id="sessionInfo" class="muted">Nicht angemeldet</div>
      </div>
      <div class="actions">
        <button id="reloadWorkerBtn" class="secondary hidden" type="button">OPC-UA Reload</button>
        <button id="logoutBtn" class="secondary hidden" type="button">Abmelden</button>
      </div>
    </header>

    <div id="statusBox" class="status"></div>
    <aside id="notificationToast" class="notification-toast" role="alert" aria-live="assertive">
      <a class="notification-toast-header" href="/logs">
        <strong id="notificationToastMessage"></strong>
        <button id="dismissNotificationToast" class="secondary small" type="button" aria-label="Benachrichtigung schließen">×</button>
      </a>
      <div id="notificationToastActionHint"></div>
    </aside>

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

  <script>
    {super_js}
    
    {page_script}
    checkSession();
  </script>
</body>
</html>"##
    );

    Html(html)
}

pub(crate) fn with_live_notification_listener(mut html: String) -> Html<String> {
    let css: &str = include_str!("../../assets/render_admin_page.css");
    let script: &str = r##"
  (async () => {
      const authResponse = await fetch("/api/auth/me", { credentials: "same-origin" });
      if (!authResponse.ok) return;

      const toast = document.createElement("aside");
      toast.className = "notification-toast";
      toast.setAttribute("role", "alert");
      toast.setAttribute("aria-live", "assertive");
      toast.innerHTML = `
        <a class="notification-toast-header" href="/logs">
          <strong></strong>
          <button type="button" aria-label="Benachrichtigung schließen">×</button>
        </a>
        <div></div>
      `;
      const message = toast.querySelector("strong");
      const actionHint = toast.querySelector("div:last-child");
      toast.querySelector("button").addEventListener("click", () => toast.classList.remove("visible"));
      document.body.appendChild(toast);

      const stream = new EventSource("/api/notifications/stream");
      stream.addEventListener("notification", (event) => {
        try {
          const notification = JSON.parse(event.data);
          if (notification.kind !== "server_unreachable" && notification.kind !== "alarm_triggered") return;
          const titlePrefix = notification.title ? `${notification.title}: ` : "";
          const msgText = typeof notification.message === "string" ? notification.message : "";
          message.textContent = `${titlePrefix}${msgText}`.trim();
          actionHint.textContent = typeof notification.action_hint === "string" ? notification.action_hint : "";
          toast.classList.add("visible");
        } catch (error) {
          console.error("Systembenachrichtigung konnte nicht verarbeitet werden:", error);
        }
      });
    })().catch((error) => console.error("Benachrichtigungskanal konnte nicht gestartet werden:", error));
 
    "##;

    let html_part: String = format!("<style>{}</style><script>{}</script>", css, script);
    //     let listener = r##"
    //   <style>
    //     .notification-toast {
    //       display: none;
    //       position: fixed;
    //       top: 1rem;
    //       right: 1rem;
    //       z-index: 1100;
    //       width: min(420px, calc(100vw - 2rem));
    //       padding: 1rem;
    //       border: 1px solid #ef4444;
    //       border-radius: 8px;
    //       background: #1e293b;
    //       box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
    //       color: #fca5a5;
    //       font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif;
    //     }
    //     .notification-toast.visible { display: block; }
    //     .notification-toast-header { display: flex; justify-content: space-between; gap: 1rem; }
    //   </style>
    //   <script>
    //     (async () => {
    //       const authResponse = await fetch("/api/auth/me", { credentials: "same-origin" });
    //       if (!authResponse.ok) return;

    //       const toast = document.createElement("aside");
    //       toast.className = "notification-toast";
    //       toast.setAttribute("role", "alert");
    //       toast.setAttribute("aria-live", "assertive");
    //       toast.innerHTML = `
    //         <div class="notification-toast-header">
    //           <strong></strong>
    //           <button type="button" aria-label="Benachrichtigung schließen">×</button>
    //         </div>
    //         <div></div>
    //       `;
    //       const message = toast.querySelector("strong");
    //       const actionHint = toast.querySelector("div:last-child");
    //       toast.querySelector("button").addEventListener("click", () => toast.classList.remove("visible"));
    //       document.body.appendChild(toast);

    //       const stream = new EventSource("/api/notifications/stream");
    //       stream.addEventListener("notification", (event) => {
    //         try {
    //           const notification = JSON.parse(event.data);
    //           if (notification.kind !== "server_unreachable" && notification.kind !== "alarm_triggered") return;
    //           const titlePrefix = notification.title ? `${notification.title}: ` : "";
    //           const msgText = typeof notification.message === "string" ? notification.message : "";
    //           message.textContent = `${titlePrefix}${msgText}`.trim();
    //           actionHint.textContent = typeof notification.action_hint === "string" ? notification.action_hint : "";
    //           toast.classList.add("visible");
    //         } catch (error) {
    //           console.error("Systembenachrichtigung konnte nicht verarbeitet werden:", error);
    //         }
    //       });
    //     })().catch((error) => console.error("Benachrichtigungskanal konnte nicht gestartet werden:", error));
    //   </script>
    // "##;

    let body_close = html
        .rfind("</body>")
        .expect("UI page template must contain a closing body tag");
    html.insert_str(body_close, &html_part);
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
