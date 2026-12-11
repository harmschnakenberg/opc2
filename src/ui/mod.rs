mod certs;
pub mod charts;
pub mod dashboards;
mod overview;
mod plcs;
pub mod setpoints;
mod tags;
mod users;

use axum::response::Html;

pub(crate) use certs::certs_admin_page;
pub(crate) use charts::{chart_view_page, charts_admin_page};
pub(crate) use dashboards::{dashboard_view_page, dashboards_admin_page};
pub(crate) use overview::admin_overview_page;
pub(crate) use plcs::plcs_admin_page;
pub(crate) use setpoints::{setpoint_view_page, setpoints_admin_page};
pub(crate) use tags::tags_admin_page;
pub(crate) use users::users_admin_page;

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

    let html = format!(
        r##"<!-- html --><!doctype html>
<html lang="de">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{page_title} – Kreutzträger</title>
  <link rel="icon" type="image/svg+xml" href="/favicon.svg" />  
  <style>
    :root {{
      --bg: #0f172a;
      --panel: #1e293b;
      --panel-2: #162033;
      --text: #f1f5f9;
      --muted: #94a3b8;
      --border: #334155;
      --accent: #38bdf8;
      --accent-text: #082f49;
      --danger: #ef4444;
      --ok: #22c55e;
    }}
    * {{ box-sizing: border-box; }}
    body {{
      margin: 0;
      font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif;
      background: var(--bg);
      color: var(--text);
      line-height: 1.5;
    }}
    .container {{
      max-width: 1120px;
      margin: 1.5rem auto 3rem auto;
      padding: 0 1rem;
    }}
    nav.topbar {{
      display: flex;
      flex-wrap: wrap;
      gap: 0.5rem;
      margin-bottom: 1.25rem;
      padding-bottom: 0.75rem;
      border-bottom: 1px solid var(--border);
    }}
    nav.topbar a {{
      color: var(--muted);
      text-decoration: none;
      padding: 0.4rem 0.75rem;
      border-radius: 6px;
      font-weight: 600;
      font-size: 0.9rem;
    }}
    nav.topbar a:hover {{ background: var(--panel); color: var(--text); }}
    nav.topbar a.active {{ background: var(--accent); color: var(--accent-text); }}
    header {{
      display: flex;
      justify-content: space-between;
      align-items: center;
      flex-wrap: wrap;
      gap: 1rem;
      margin-bottom: 1.25rem;
    }}
    h1 {{ font-size: 1.4rem; margin: 0; }}
    h2 {{ font-size: 1.05rem; margin: 0 0 0.75rem 0; }}
    .card {{
      background: var(--panel);
      border: 1px solid var(--border);
      border-radius: 10px;
      padding: 1.2rem;
      margin-bottom: 1.2rem;
    }}
     .grid-1 {{
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(370px, 1fr));
      gap: 1.2rem;
    }}
    .grid-2 {{
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
      gap: 1.2rem;
    }}
    .grid-3 {{
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
      gap: 0.9rem;
    }}
    label {{
      display: block;
      font-size: 0.85rem;
      color: var(--muted);
      margin-bottom: 0.25rem;
    }}
    input, select, textarea {{
      width: 100%;
      padding: 0.55rem 0.7rem;
      border-radius: 6px;
      border: 1px solid var(--border);
      background: var(--panel-2);
      color: var(--text);
      margin-bottom: 0.75rem;
      font-family: inherit;
    }}
    button {{
      cursor: pointer;
      border: 0;
      border-radius: 6px;
      padding: 0.55rem 0.9rem;
      font-weight: 600;
      background: var(--accent);
      color: var(--accent-text);
    }}
    button.secondary {{ background: #334155; color: var(--text); }}
    button.danger {{ background: var(--danger); color: #fff; padding: 0.35rem 0.65rem; font-size: 0.85rem; }}
    button.small {{ padding: 0.35rem 0.65rem; font-size: 0.85rem; }}
    .actions {{ display: flex; gap: 0.4rem; flex-wrap: wrap; }}
    table {{
      width: 100%;
      border-collapse: collapse;
      font-size: 0.9rem;
    }}
    th, td {{
      text-align: left;
      padding: 0.55rem 0.5rem;
      border-bottom: 1px solid var(--border);
      vertical-align: middle;
    }}
    th {{ color: var(--muted); font-weight: 600; }}
    code {{
      background: var(--panel-2);
      padding: 0.15rem 0.35rem;
      border-radius: 4px;
      font-size: 0.85em;
    }}
    .status {{
      padding: 0.65rem 0.9rem;
      border-radius: 8px;
      margin-bottom: 1rem;
      display: none;
      font-size: 0.9rem;
    }}
    .status.ok {{ display: block; background: rgba(34, 197, 94, 0.15); border: 1px solid var(--ok); color: #86efac; }}
    .status.err {{ display: block; background: rgba(239, 68, 68, 0.15); border: 1px solid var(--danger); color: #fca5a5; }}
    .hidden {{ display: none; }}
    .muted {{ color: var(--muted); font-size: 0.88rem; }}
  </style>
</head>
<body>
  <div class="container">
    <svg id="kkt-logo" xmlns="http://www.w3.org/2000/svg" style="position:absolute; top:0.5rem; left:0.5rem; width:35px; background-color:white; border-radius: 1px;" viewBox="0 0 39 39">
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
    const statusBox = document.getElementById("statusBox");
    const loginCard = document.getElementById("loginCard");
    const appSection = document.getElementById("appSection");
    const logoutBtn = document.getElementById("logoutBtn");
    const reloadWorkerBtn = document.getElementById("reloadWorkerBtn");
    const sessionInfo = document.getElementById("sessionInfo");
    let currentUser = null;
    window.currentUserRole = "viewer";

    function showStatus(msg, isError = false) {{
      statusBox.textContent = msg;
      statusBox.className = "status " + (isError ? "err" : "ok");
    }}

    function clearStatus() {{
      statusBox.className = "status";
      statusBox.textContent = "";
    }}

    function escapeHtml(value) {{
      return String(value ?? "")
        .replaceAll("&", "&amp;")
        .replaceAll("<", "&lt;")
        .replaceAll(">", "&gt;")
        .replaceAll('"', "&quot;");
    }}
    
    function http_status_text(status_code) {{
        switch (status_code) {{
          case 200: return "200 Anfrage war erfolgreich";
          case 201: return "201 Ressource wurde erfolgreich erstellt";
          case 204: return "204 Anfrage war erfolgreich, aber kein Inhalt vorhanden";
          case 400: return "400 Ungültige Anfrage";
          case 401: return "401 Nicht autorisiert";
          case 403: return "403 Zugriff verweigert";
          case 404: return "404 Ressource nicht gefunden";
          case 409: return "409 Conflict";
          case 429: return "429 Zu viele Anfragen (Rate-Limit)";
          case 500: return "500 Interner Serverfehler";
          case 502: return "502 Ungültige Antwort vom Upstream-Server";
          case 503: return "503 Server vorübergehend überlastet oder in Wartung";
          case 504: return "504 Gateway Timeout";
          default: return "500 Unknown Status";
        }}
    }}
      
    async function apiFetch(url, options = {{}}) {{
      const isBinary = options.body instanceof ArrayBuffer || options.body instanceof Uint8Array || options.body instanceof Blob;
      const defaultHeaders = isBinary ? {{}} : {{ "Content-Type": "application/json" }};
      return fetch(url, {{
        credentials: "same-origin",
        headers: {{ ...defaultHeaders, ...(options.headers || {{}}) }},
        ...options,
      }});
    }}

    async function refreshCurrentUserRole() {{
      try {{
        const resp = await apiFetch("/api/auth/me");
        if (resp.ok) {{
          const me = await resp.json();
          window.currentUserRole = String(me.role || "viewer").toLowerCase();
          return me;
        }}
      }} catch (_) {{}}
      window.currentUserRole = "viewer";
      return null;
    }}

    async function checkSession() {{
      const me = await refreshCurrentUserRole();
      if (me) {{
        currentUser = me;
        loginCard.classList.add("hidden");
        appSection.classList.remove("hidden");
        logoutBtn.classList.remove("hidden");
        reloadWorkerBtn.classList.toggle("hidden", window.currentUserRole !== "admin");
        sessionInfo.textContent = `Angemeldet als ${{currentUser.username}} (${{currentUser.role}})`;
        if (typeof onAuthenticated === "function") {{
          await onAuthenticated();
        }}
      }} else {{
        currentUser = null;
        window.currentUserRole = "viewer";
        loginCard.classList.remove("hidden");
        appSection.classList.add("hidden");
        logoutBtn.classList.add("hidden");
        reloadWorkerBtn.classList.add("hidden");
        sessionInfo.textContent = "Nicht angemeldet";
      }}
    }}

    document.getElementById("loginForm").addEventListener("submit", async (e) => {{
      e.preventDefault();
      clearStatus();
      const username = document.getElementById("loginUser").value.trim();
      const password = document.getElementById("loginPass").value;
      const resp = await apiFetch("/api/auth/login", {{
        method: "POST",
        body: JSON.stringify({{ username, password }}),
      }});
      if (resp.ok) {{
        document.getElementById("loginPass").value = "";
        showStatus("Erfolgreich angemeldet.");
        await checkSession();
      }} else {{
        showStatus((await resp.text()) || "Login fehlgeschlagen.", true);
      }}
    }});

    logoutBtn.addEventListener("click", async () => {{
      clearStatus();
      await apiFetch("/api/auth/logout", {{ method: "POST" }});
      showStatus("Abgemeldet.");
      await checkSession();
    }});

    reloadWorkerBtn.addEventListener("click", async () => {{
      clearStatus();
      const resp = await apiFetch("/api/reload", {{ method: "POST" }});
      if (resp.ok) {{
        const data = await resp.json();
        showStatus(`OPC-UA Worker-Reload ausgelöst (Generation ${{data.generation}}).`);
      }} else {{
        showStatus((await resp.text()) || "Reload fehlgeschlagen.", true);
      }}
    }});

    {page_script}

    checkSession();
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