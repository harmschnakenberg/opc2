use super::render_admin_page;
use axum::response::Html;

/// Admin-Seite zur Parametrierung von Grid-Dashboards (`GET /admin/dashboards`).
pub(crate) async fn dashboards_admin_page() -> Html<String> {
    let main_html = r##"
      <section class="card">
        <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:0.75rem;">
          <h2 style="margin:0;">Gespeicherte Dashboards</h2>
          <button id="refreshDashboardsBtn" class="secondary small" type="button">Neu laden</button>
        </div>
        <table>
          <thead>
            <tr>
              <th>ID</th>
              <th>Titel</th>
              <th>Widgets</th>
              <th>Ansicht</th>
              <th>Aktionen</th>
            </tr>
          </thead>
          <tbody id="dashboardsBody"></tbody>
        </table>
      </section>

      <section class="card">
        <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:0.75rem;">
          <h2 id="dashFormTitle" style="margin:0;">Neues Dashboard anlegen</h2>
          <button id="cancelEditDashBtn" class="secondary small hidden" type="button">Abbrechen</button>
        </div>
        <form id="dashboardForm">
          <input id="editDashId" type="hidden" />
          <div class="grid-2">
            <div>
              <label for="dashTitle">Dashboard-Titel</label>
              <input id="dashTitle" required placeholder="z. B. Linie 1 Übersicht" />
            </div>
            <div>
              <label for="dashCols">Grid-Spalten (CSS Grid)</label>
              <input id="dashCols" type="number" min="1" max="6" value="3" />
            </div>
          </div>

          <h2 style="margin-top:0.5rem;">Widget hinzufügen</h2>
          <div class="grid-3">
            <div>
              <label for="wTitle">Widget-Titel</label>
              <input id="wTitle" placeholder="z. B. Kesseldruck" />
            </div>
            <div>
              <label for="wType">Widget-Typ</label>
              <select id="wType">
                <option value="gauge" selected>Gauge (Tacho/Skala)</option>
                <option value="value">Numerischer Wert</option>
              </select>
            </div>
            <div>
              <label for="wTagSelect">Tag (nach Name)</label>
              <select id="wTagSelect" style="margin-bottom:0;"></select>
            </div>
            <div>
              <label for="wMin">Min (für Gauge)</label>
              <input id="wMin" type="number" step="any" value="0" />
            </div>
            <div>
              <label for="wMax">Max (für Gauge)</label>
              <input id="wMax" type="number" step="any" value="100" />
            </div>
            <div>
              <label for="wUnit">Einheit</label>
              <input id="wUnit" placeholder="z. B. bar, °C" />
            </div>
          </div>
          <button id="addWidgetBtn" class="secondary small" type="button" style="margin-bottom:0.9rem;">+ Widget zur Liste hinzufügen</button>

          <table>
            <thead>
              <tr>
                <th>Titel</th>
                <th>Typ</th>
                <th>Tag-ID</th>
                <th>Bereich</th>
                <th>Einheit</th>
                <th>Aktion</th>
              </tr>
            </thead>
            <tbody id="widgetsPreviewBody"></tbody>
          </table>

          <div style="margin-top:1rem;">
            <button type="submit">Dashboard speichern</button>
          </div>
        </form>
      </section>
    "##;

    let page_script = r##"
      const dashboardsBody = document.getElementById("dashboardsBody");
      const dashboardForm = document.getElementById("dashboardForm");
      const editDashId = document.getElementById("editDashId");
      const dashFormTitle = document.getElementById("dashFormTitle");
      const cancelEditDashBtn = document.getElementById("cancelEditDashBtn");
      const widgetsPreviewBody = document.getElementById("widgetsPreviewBody");
      const wTagSelect = document.getElementById("wTagSelect");

      let draftWidgets = [];
      let dashTagNameById = {};

      async function loadDashAvailableTags() {
        const plcResp = await apiFetch("/api/plcs");
        if (!plcResp.ok) return;
        const plcs = await plcResp.json();
        wTagSelect.innerHTML = "";
        dashTagNameById = {};

        for (const plc of plcs) {
          const tResp = await apiFetch(`/api/plcs/${plc.id}/tags`);
          if (!tResp.ok) continue;
          const tags = await tResp.json();
          for (const t of tags) {
            dashTagNameById[t.id] = t.name;
            const opt = document.createElement("option");
            opt.value = String(t.id);
            opt.textContent = `${t.name} (${plc.name}, ${t.data_type})`;
            wTagSelect.appendChild(opt);
          }
        }
      }

      function renderDraftWidgets() {
        widgetsPreviewBody.innerHTML = "";
        if (draftWidgets.length === 0) {
          widgetsPreviewBody.innerHTML = `<tr><td colspan="6" class="muted">Noch keine Widgets hinzugefügt.</td></tr>`;
          return;
        }
        draftWidgets.forEach((w, idx) => {
          const tagLabel = dashTagNameById[w.tag_id]
            ? `${escapeHtml(dashTagNameById[w.tag_id])} (#${w.tag_id})`
            : `#${w.tag_id}`;
          const tr = document.createElement("tr");
          tr.innerHTML = `
            <td>${escapeHtml(w.title || dashTagNameById[w.tag_id] || ("Tag #" + w.tag_id))}</td>
            <td><code>${escapeHtml(w.type)}</code></td>
            <td>${tagLabel}</td>
            <td>${w.min} .. ${w.max}</td>
            <td>${escapeHtml(w.unit || "")}</td>
            <td><button class="danger" type="button" data-rm="${idx}">Entfernen</button></td>
          `;
          tr.querySelector("button[data-rm]").addEventListener("click", () => {
            draftWidgets.splice(idx, 1);
            renderDraftWidgets();
          });
          widgetsPreviewBody.appendChild(tr);
        });
      }

      function resetDashboardForm() {
        dashboardForm.reset();
        editDashId.value = "";
        draftWidgets = [];
        dashFormTitle.textContent = "Neues Dashboard anlegen";
        cancelEditDashBtn.classList.add("hidden");
        renderDraftWidgets();
      }

      function startEditDashboard(d) {
        editDashId.value = d.id;
        document.getElementById("dashTitle").value = d.title;
        let parsed = [];
        try { parsed = JSON.parse(d.widgets_json); } catch (_) {}
        draftWidgets = Array.isArray(parsed) ? parsed : [];
        dashFormTitle.textContent = `Dashboard #${d.id} bearbeiten`;
        cancelEditDashBtn.classList.remove("hidden");
        renderDraftWidgets();
      }

    document.getElementById("addWidgetBtn").addEventListener("click", () => {
        const tagId = parseInt(wTagSelect.value, 10);
        if (!Number.isFinite(tagId) || tagId <= 0) {
          showStatus("Bitte einen gültigen Tag für das Widget auswählen.", true);
          return;
        }
        draftWidgets.push({
          id: "w_" + Date.now() + "_" + Math.floor(Math.random() * 1000),
          title: document.getElementById("wTitle").value.trim() || dashTagNameById[tagId] || `Tag #${tagId}`,
          type: document.getElementById("wType").value,
          tag_id: tagId,
          min: parseFloat(document.getElementById("wMin").value) || 0,
          max: parseFloat(document.getElementById("wMax").value) || 100,
          unit: document.getElementById("wUnit").value.trim(),
        });
        renderDraftWidgets();
      });

      async function loadDashboards() {
        const resp = await apiFetch("/api/dashboards");
        if (!resp.ok) {
          showStatus("Dashboards konnten nicht geladen werden (" + resp.status + ").", true);
          return;
        }
        const list = await resp.json();
        dashboardsBody.innerHTML = "";
        if (!Array.isArray(list) || list.length === 0) {
          dashboardsBody.innerHTML = `<tr><td colspan="5" class="muted">Noch keine Dashboards vorhanden.</td></tr>`;
          return;
        }
        for (const d of list) {
          let count = 0;
          try { const arr = JSON.parse(d.widgets_json); if (Array.isArray(arr)) count = arr.length; } catch (_) {}
          const tr = document.createElement("tr");
          tr.innerHTML = `
            <td>${d.id}</td>
            <td>${escapeHtml(d.title)}</td>
            <td>${count}</td>
            <td><a href="/dashboard/${d.id}"><code>/dashboard/${d.id}</code></a></td>
            <td class="actions">
              <button class="secondary small" type="button" data-edit="${d.id}">Bearbeiten</button>
              <button class="danger" type="button" data-del="${d.id}">Löschen</button>
            </td>
          `;
          tr.querySelector("button[data-edit]").addEventListener("click", () => startEditDashboard(d));
          tr.querySelector("button[data-del]").addEventListener("click", () => deleteDashboard(d));
          dashboardsBody.appendChild(tr);
        }
      }

      async function deleteDashboard(d) {
        if (!confirm(`Dashboard '${d.title}' (ID ${d.id}) löschen?`)) return;
        const resp = await apiFetch(`/api/dashboards/${d.id}`, { method: "DELETE" });
        if (resp.status === 204) {
          showStatus(`Dashboard '${d.title}' gelöscht.`);
          if (editDashId.value === String(d.id)) resetDashboardForm();
          await loadDashboards();
        } else {
          showStatus((await resp.text()) || "Löschen fehlgeschlagen.", true);
        }
      }

      dashboardForm.addEventListener("submit", async (e) => {
        e.preventDefault();
        clearStatus();
        const payload = {
          title: document.getElementById("dashTitle").value.trim(),
          widgets: draftWidgets,
        };
        const id = editDashId.value;
        const resp = id
          ? await apiFetch(`/api/dashboards/${id}`, { method: "PUT", body: JSON.stringify(payload) })
          : await apiFetch("/api/dashboards", { method: "POST", body: JSON.stringify(payload) });

        if (resp.ok) {
          showStatus("Dashboard gespeichert.");
          resetDashboardForm();
          await loadDashboards();
        } else {
          showStatus((await resp.text()) || "Speichern fehlgeschlagen.", true);
        }
      });

      document.getElementById("refreshDashboardsBtn").addEventListener("click", loadDashboards);
      cancelEditDashBtn.addEventListener("click", resetDashboardForm);

      async function onAuthenticated() {
        await loadDashAvailableTags();
        renderDraftWidgets();
        await loadDashboards();
      }
    "##;

    render_admin_page(
        "Dashboard-Konfiguration",
        "dashboards",
        main_html,
        page_script,
    )
}

/// Grid-Dashboard-Ansicht mit Gauges und Session-/Dashboard-gebundener Subscription (`GET /dashboard/:dashboard_id`).
pub(crate) async fn dashboard_view_page() -> Html<String> {
    Html(r##"<!doctype html>
<html lang="de">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Grid-Dashboard – OPC-UA Logger</title>
  <style>
    :root {
      --bg: #0f172a;
      --panel: #1e293b;
      --panel-2: #162033;
      --text: #f1f5f9;
      --muted: #94a3b8;
      --border: #334155;
      --accent: #38bdf8;
    }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif;
      background: var(--bg);
      color: var(--text);
    }
    .wrap { max-width: 1280px; margin: 1.5rem auto 3rem; padding: 0 1rem; }
    header {
      display: flex;
      justify-content: space-between;
      align-items: center;
      flex-wrap: wrap;
      gap: 1rem;
      margin-bottom: 1.25rem;
    }
    .grid-board {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
      gap: 1rem;
    }
    .widget-card {
      background: var(--panel);
      border: 1px solid var(--border);
      border-radius: 10px;
      padding: 1rem;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: space-between;
      min-height: 210px;
    }
    .widget-title { width: 100%; font-weight: 700; font-size: 1rem; margin-bottom: 0.4rem; }
    .widget-val { font-family: monospace; font-size: 1.5rem; font-weight: 700; color: var(--accent); }
    .muted { color: var(--muted); font-size: 0.85rem; }
    a.btn {
      background: #334155;
      color: var(--text);
      text-decoration: none;
      padding: 0.45rem 0.8rem;
      border-radius: 6px;
      font-weight: 600;
      font-size: 0.9rem;
    }
  </style>
</head>
<body>
  <div class="wrap">
    <header>
      <div>
        <h1 id="dashTitle" style="margin:0;">Dashboard wird geladen...</h1>
        <div id="dashSub" class="muted">Aktive Session-Subscription wird aufgebaut...</div>
      </div>
      <a class="btn" href="/admin/dashboards">Konfiguration</a>
    </header>
    <div id="gridBoard" class="grid-board"></div>
  </div>

  <script>
    const dashboardId = parseInt(window.location.pathname.split("/").filter(Boolean).pop(), 10);
    const leaseId = "lease_" + Math.random().toString(36).slice(2) + "_" + Date.now();
    const gridBoard = document.getElementById("gridBoard");

    let widgets = [];
    let latestMap = {};

    function gaugeSvg(value, min, max, unit) {
      const span = Math.max(0.0001, max - min);
      const ratio = Math.min(1, Math.max(0, (value - min) / span));
      const angle = -135 + ratio * 270;
      const rad = (angle - 90) * Math.PI / 180;
      const cx = 100, cy = 95, r = 68;
      const nx = cx + r * Math.cos(rad);
      const ny = cy + r * Math.sin(rad);
      return `
        <svg viewBox="0 0 200 125" width="210" height="132">
          <path d="M 38 112 A 68 68 0 1 1 162 112" fill="none" stroke="#334155" stroke-width="12" stroke-linecap="round"/>
          <line x1="${cx}" y1="${cy}" x2="${nx.toFixed(1)}" y2="${ny.toFixed(1)}" stroke="#38bdf8" stroke-width="4" stroke-linecap="round"/>
          <circle cx="${cx}" cy="${cy}" r="6" fill="#f1f5f9"/>
          <text x="${cx}" y="120" text-anchor="middle" fill="#f1f5f9" font-family="monospace" font-size="14">${Number(value).toFixed(2)} ${unit || ""}</text>
        </svg>
      `;
    }

    function renderWidgets() {
      gridBoard.innerHTML = "";
      for (const w of widgets) {
        const entry = latestMap[w.tag_id];
        const val = entry ? entry.value : 0;
        const card = document.createElement("div");
        card.className = "widget-card";
        const bodyHtml = w.type === "gauge"
          ? gaugeSvg(val, w.min ?? 0, w.max ?? 100, w.unit || "")
          : `<div class="widget-val">${entry ? Number(val).toFixed(2) : "-"} ${w.unit || ""}</div>`;
        card.innerHTML = `
          <div class="widget-title">${w.title || ("Tag #" + w.tag_id)}</div>
          ${bodyHtml}
          <div class="muted">Tag #${w.tag_id}${entry ? " · " + new Date(entry.timestamp_ms).toLocaleTimeString() : ""}</div>
        `;
        gridBoard.appendChild(card);
      }
    }

    async function sendHeartbeat() {
      await fetch(`/api/dashboards/${dashboardId}/lease`, {
        method: "POST",
        credentials: "same-origin",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ lease_id: leaseId }),
      });
    }

    function releaseLeaseOnExit() {
      fetch(`/api/dashboards/${dashboardId}/lease?lease_id=${encodeURIComponent(leaseId)}`, {
        method: "DELETE",
        credentials: "same-origin",
        keepalive: true,
      }).catch(() => {});
    }

    async function pollLiveValues() {
      const ids = [...new Set(widgets.map((w) => w.tag_id).filter(Boolean))];
      if (ids.length === 0) return;
      const resp = await fetch(`/api/live-values?tag_ids=${encodeURIComponent(ids.join(","))}`, {
        credentials: "same-origin",
      });
      if (resp.ok) {
        const arr = await resp.json();
        for (const item of arr) {
          latestMap[item.tag_id] = item;
        }
        renderWidgets();
      }
    }

    window.addEventListener("pagehide", releaseLeaseOnExit);
    window.addEventListener("beforeunload", releaseLeaseOnExit);

    (async function init() {
      const resp = await fetch(`/api/dashboards/${dashboardId}`, { credentials: "same-origin" });
      if (resp.status === 401) {
        window.location.href = "/admin";
        return;
      }
      if (!resp.ok) {
        document.getElementById("dashTitle").textContent = "Dashboard nicht gefunden";
        return;
      }
      const cfg = await resp.json();
      document.getElementById("dashTitle").textContent = cfg.title;
      document.title = cfg.title + " – Dashboard";
      try { widgets = JSON.parse(cfg.widgets_json) || []; } catch (_) { widgets = []; }
      document.getElementById("dashSub").textContent = `Dashboard #${cfg.id} · Lease ${leaseId}`;

      await sendHeartbeat();
      await pollLiveValues();
      setInterval(sendHeartbeat, 8000);
      setInterval(pollLiveValues, 1000);
    })();
  </script>
</body>
</html>"##.to_string())
}
