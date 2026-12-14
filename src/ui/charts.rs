use super::{render_admin_page, with_live_notification_listener};
use axum::response::Html;

/// Liefert die Admin-Seite zur Parametrierung von Charts (`GET /admin/charts`).
pub(crate) async fn charts_admin_page() -> Html<String> {
    let main_html = r##"<!-- html -->
      <section class="card">
        <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:0.75rem;">
          <h2 style="margin:0;">Gespeicherte Charts</h2>
          <button id="refreshChartsBtn" class="secondary small" type="button">Neu laden</button>
        </div>
        <table>
          <thead>
            <tr>
              <th>ID</th>
              <th>Titel</th>
              <th>Tag-IDs</th>
              <th>Standardbereich</th>
              <th>Ansicht</th>
              <th>Aktionen</th>
            </tr>
          </thead>
          <tbody id="chartsBody"></tbody>
        </table>
      </section>

      <section class="card">
        <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:0.75rem;">
          <h2 id="chartFormTitle" style="margin:0;">Neues Chart anlegen</h2>
          <button id="cancelEditChartBtn" class="secondary small hidden" type="button">Abbrechen</button>
        </div>
        <form id="chartForm">
          <input id="editChartId" type="hidden" />
         <div class="grid-2">
            <div>
              <label for="chartTitle">Titel</label>
              <input id="chartTitle" required placeholder="z. B. Raum 1 Raumtemperaturen" />
            </div>
            <div>
              <label for="chartDefaultHours">Standard-Zeitbereich (Stunden)</label>
              <input id="chartDefaultHours" type="number" min="1" max="2160" value="8" required />
            </div>
          </div>

          <div style="margin-bottom:0.9rem;">
            <label>Konfigurierte Tags auswählen (nach Name)</label>
            <div id="chartTagPicker" style="max-height:220px; overflow-y:auto; border:1px solid var(--border); border-radius:8px; padding:0.6rem; background:var(--panel-2);">
              <span class="muted">Lade verfügbare Tags...</span>
            </div>
          </div>
          <button type="submit">Chart speichern</button>
        </form>
      </section>
    "##;

    let page_script = r##"//js
      const chartsBody = document.getElementById("chartsBody");
      const chartForm = document.getElementById("chartForm");
      const editChartId = document.getElementById("editChartId");
      const chartFormTitle = document.getElementById("chartFormTitle");
      const cancelEditChartBtn = document.getElementById("cancelEditChartBtn");
      const chartTagPicker = document.getElementById("chartTagPicker");

      let availableTags = []; // [{ id, name, data_type, plcName }]
      let tagNameById = {};

      /*
      function http_status_text(status_code) {
        switch (status_code) {
          case 200: return "200 Anfrage war erfolgreich.";
          case 201: return "201 Ressource wurde erfolgreich erstellt.";
          case 204: return "204 Anfrage war erfolgreich, aber kein Inhalt vorhanden.";
          case 400: return "400 Ungültige Anfrage.";
          case 401: return "401 Nicht autorisiert.";
          case 403: return "403 Zugriff verweigert.";
          case 404: return "404 Ressource nicht gefunden.";
          case 409: return "409 Conflict";
          case 429: return "429 Zu viele Anfragen (Rate-Limit).";
          case 500: return "500 Interner Serverfehler.";
          case 502: return "502 Ungültige Antwort vom Upstream-Server.";
          case 503: return "503 Server vorübergehend überlastet oder in Wartung.";
          case 504: return "504 Gateway Timeout.";
          default: return "500 Unknown Status";
        }
      }
*/

      function applyAdminRolePermissions() {
          const isAdmin = window.currentUserRole === "admin";
          if (typeof plcForm !== "undefined" && plcForm) {
            plcForm.closest("section")?.classList.toggle("hidden", !isAdmin);
          }
          if (typeof tagForm !== "undefined" && tagForm) {
            tagForm.closest("section")?.classList.toggle("hidden", !isAdmin);
          }
          document.querySelectorAll("button[data-edit], button[data-del]").forEach((btn) => {
            btn.classList.toggle("hidden", !isAdmin);
          });
      }

      function applyChartDashboardRolePermissions() {
          const canEdit =
            window.currentUserRole === "admin" || window.currentUserRole === "operator";
          const formSection = document.querySelector("#chartForm, #dashboardForm")?.closest("section");
          if (formSection) formSection.classList.toggle("hidden", !canEdit);
          document
            .querySelectorAll("button[data-edit], button[data-del], button[data-edit-w], button[data-rm]")
            .forEach((btn) => {
              btn.classList.toggle("hidden", !canEdit);
            });
      }

      async function loadAvailableTags() {
        const plcResp = await apiFetch("/api/plcs");
        if (!plcResp.ok) return;
        const plcs = await plcResp.json();
        const collected = [];
        const map = {};

        for (const plc of plcs) {
          const tResp = await apiFetch(`/api/plcs/${plc.id}/tags`);
          if (!tResp.ok) continue;
          const tags = await tResp.json();
          for (const t of tags) {
            collected.push({ ...t, plcName: plc.name });
            map[t.id] = t.name;
          }
        }
        availableTags = collected;
        tagNameById = map;
        renderTagPicker([]);
      }

      function renderTagPicker(selectedIds) {
        const selectedSet = new Set((selectedIds || []).map(Number));
        chartTagPicker.innerHTML = "";
        if (availableTags.length === 0) {
          chartTagPicker.innerHTML = `<span class="muted">Keine Tags konfiguriert.</span>`;
          return;
        }
        for (const t of availableTags) {
          const lbl = document.createElement("label");
          lbl.style.cssText = "display:flex; align-items:center; gap:0.5rem; padding:0.25rem 0; color:var(--text); cursor:pointer;";
          const cb = document.createElement("input");
          cb.type = "checkbox";
          cb.value = String(t.id);
          cb.checked = selectedSet.has(Number(t.id));
          cb.style.cssText = "width:auto; margin:0;";
          lbl.appendChild(cb);
          const span = document.createElement("span");
          span.innerHTML = `<strong>${escapeHtml(t.name)}</strong> <span class="muted">(${escapeHtml(t.plcName)} · ${escapeHtml(t.data_type)})</span>`;
          lbl.appendChild(span);
          chartTagPicker.appendChild(lbl);
        }
      }

      function getSelectedChartTagIds() {
        return [...chartTagPicker.querySelectorAll('input[type="checkbox"]:checked')].map((cb) =>
          parseInt(cb.value, 10)
        );
      }

    
    
    
    
      function resetChartForm() {
        chartForm.reset();
        editChartId.value = "";
        document.getElementById("chartDefaultHours").value = "8";
        chartFormTitle.textContent = "Neues Chart anlegen";
        cancelEditChartBtn.classList.add("hidden");
        renderTagPicker([]);
      }

      function startEditChart(c) {
        editChartId.value = c.id;
        document.getElementById("chartTitle").value = c.title;
        let ids = [];
        try { ids = JSON.parse(c.tag_ids_json); } catch (_) {}
        renderTagPicker(Array.isArray(ids) ? ids : []);
        document.getElementById("chartDefaultHours").value = c.default_range_hours;
        chartFormTitle.textContent = `Chart #${c.id} bearbeiten`;
        cancelEditChartBtn.classList.remove("hidden");
      }

      async function loadCharts() {
        const resp = await apiFetch("/api/charts");
        if (!resp.ok) {
          showStatus("Charts konnten nicht geladen werden (" + http_status_text(resp.status) + ").", true);
          return;
        }
        const charts = await resp.json();
        chartsBody.innerHTML = "";
        if (!Array.isArray(charts) || charts.length === 0) {
          chartsBody.innerHTML = `<tr><td colspan="6" class="muted">Noch keine Charts parametriert.</td></tr>`;
          return;
        }
        for (const c of charts) {
          const tr = document.createElement("tr");
          tr.innerHTML = `
            <td>${c.id}</td>
            <td>${escapeHtml(c.title)}</td>
            <td><code>${escapeHtml(c.tag_ids_json)}</code></td>
            <td>${c.default_range_hours} h</td>
            <td><a href="/chart/${c.id}"><code>/chart/${c.id}</code></a></td>
            <td class="actions">
              <button class="secondary small" data-edit="${c.id}" type="button">Bearbeiten</button>
              <button class="danger" data-del="${c.id}" type="button">Löschen</button>
            </td>
          `;
          tr.querySelector("button[data-edit]").addEventListener("click", () => startEditChart(c));
          tr.querySelector("button[data-del]").addEventListener("click", () => deleteChart(c));
          chartsBody.appendChild(tr);
        }
        applyChartDashboardRolePermissions();
      }

      async function deleteChart(c) {
        if (!confirm(`Chart '${c.title}' (ID ${c.id}) löschen?`)) return;
        const resp = await apiFetch(`/api/charts/${c.id}`, { method: "DELETE" });
        if (resp.status === 204) {
          showStatus(`Chart '${c.title}' gelöscht.`);
          if (editChartId.value === String(c.id)) resetChartForm();
          await loadCharts();
        } else {
          showStatus((await resp.text()) || "Löschen fehlgeschlagen.", true);
        }
      }

      chartForm.addEventListener("submit", async (e) => {
        e.preventDefault();
        clearStatus();
        const tagIds = getSelectedChartTagIds();
          if (tagIds.length === 0) {
            showStatus("Bitte mindestens einen Tag auswählen.", true);
            return;
          }

        const payload = {
          title: document.getElementById("chartTitle").value.trim(),
          tag_ids: tagIds,
          default_range_hours: parseInt(document.getElementById("chartDefaultHours").value, 10),
        };
        const id = editChartId.value;
        const resp = id
          ? await apiFetch(`/api/charts/${id}`, { method: "PUT", body: JSON.stringify(payload) })
          : await apiFetch("/api/charts", { method: "POST", body: JSON.stringify(payload) });

        if (resp.ok) {
          showStatus("Chart-Konfiguration gespeichert.");
          resetChartForm();
          await loadCharts();
        } else {
          showStatus((await resp.text()) || "Speichern fehlgeschlagen.", true);
        }
      });

      document.getElementById("refreshChartsBtn").addEventListener("click", loadCharts);
      cancelEditChartBtn.addEventListener("click", resetChartForm);

      async function onAuthenticated() {
        await loadAvailableTags();
        await loadCharts();
        applyAdminRolePermissions();
        applyChartDashboardRolePermissions()
      }
    "##;

    render_admin_page("Chart-Konfiguration", "charts", main_html, page_script)
}

/// Liefert die interaktive SVG-Chart-Ansicht unter `/chart/:chart_id`.
pub(crate) async fn chart_view_page() -> Html<String> {
    with_live_notification_listener(r##"<!-- html -->
    <!doctype html>
<html lang="de">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Chart-Ansicht – OPC-UA Logger</title>
  <style>
    :root {
      --bg: #0f172a;
      --panel: #1e293b;
      --panel-2: #162033;
      --text: #f1f5f9;
      --muted: #94a3b8;
      --border: #334155;
      --accent: #38bdf8;
      --accent-text: #082f49;
      --start-col: #38bdf8;
      --end-col: #f59e0b;
    }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif;
      background: var(--bg);
      color: var(--text);
      line-height: 1.5;
    }
    .wrap { max-width: 1240px; margin: 1.5rem auto 3rem; padding: 0 1rem; }
    .card {
      background: var(--panel);
      border: 1px solid var(--border);
      border-radius: 10px;
      padding: 1.1rem;
      margin-bottom: 1rem;
    }
    .toolbar {
      display: flex;
      flex-wrap: wrap;
      gap: 0.75rem;
      align-items: end;
      justify-content: space-between;
    }
    .controls-row { display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: end; }
    label { display: block; font-size: 0.82rem; color: var(--muted); margin-bottom: 0.25rem; }
    input, button {
      border-radius: 6px;
      font-family: inherit;
    }
    input[type="datetime-local"] {
      padding: 0.45rem 0.6rem;
      border: 1px solid var(--border);
      background: var(--panel-2);
      color: var(--text);
    }
    button {
      cursor: pointer;
      border: 0;
      padding: 0.5rem 0.85rem;
      font-weight: 600;
      background: var(--accent);
      color: var(--accent-text);
    }
    button.secondary { background: #334155; color: var(--text); }
    button:disabled { opacity: 0.45; cursor: not-allowed; }
    .chart-stage {
      position: relative;
      width: 100%;
    }
    #svgHost { width: 100%; overflow-x: auto; }
    #svgHost svg { width: 100%; height: auto; display: block; border-radius: 8px; }
    .chart-cursor-line {
      position: absolute;
      top: 0;
      bottom: 0;
      width: 2px;
      pointer-events: none;
      transform: translateX(-1px);
    }
    .chart-cursor-line.start-line {
      background: var(--start-col);
      box-shadow: 0 0 8px rgba(56, 189, 248, 0.75);
    }
    .chart-cursor-line.end-line {
      background: var(--end-col);
      box-shadow: 0 0 8px rgba(245, 158, 11, 0.75);
    }
    .chart-cursor-badge {
      position: absolute;
      top: 6px;
      left: 6px;
      background: rgba(15, 23, 42, 0.94);
      font-family: monospace;
      font-size: 0.75rem;
      padding: 0.16rem 0.45rem;
      border-radius: 4px;
      white-space: nowrap;
      pointer-events: auto;
      cursor: ew-resize;
      touch-action: none;
      user-select: none;
      z-index: 4;
    }
    .start-line .chart-cursor-badge {
      border: 1px solid var(--start-col);
      color: #bae6fd;
    }
    .end-line .chart-cursor-badge {
      top: 30px;
      border: 1px solid var(--end-col);
      color: #fde68a;
    }
    .zoom-actions {
      display: flex;
      gap: 0.5rem;
      align-items: center;
      margin-top: 0.85rem;
    }
    .legend-grid {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(380px, 1fr));
      gap: 0.65rem;
      margin-top: 0.75rem;
    }
    .legend-item {
      background: var(--panel-2);
      border: 1px solid var(--border);
      border-radius: 8px;
      padding: 0.65rem 0.8rem;
      display: flex;
      justify-content: space-between;
      align-items: center;
      gap: 0.75rem;
    }
    .legend-values {
      display: flex;
      align-items: center;
      gap: 0.65rem;
      text-align: right;
    }
    .legend-val-box {
      display: flex;
      flex-direction: column;
      align-items: flex-end;
    }
    .legend-val-caption {
      font-size: 0.7rem;
      font-family: monospace;
      line-height: 1.1;
    }
    .legend-val-start {
      font-family: monospace;
      font-size: 1rem;
      font-weight: 700;
      color: var(--start-col);
    }
    .legend-val-end {
      font-family: monospace;
      font-size: 1.05rem;
      font-weight: 700;
      color: var(--end-col);
    }
    .muted { color: var(--muted); font-size: 0.88rem; }
  </style>
</head>
<body>
  <div class="wrap">
    <div class="card">
      <div class="toolbar">
        <div>
          <h1 id="chartTitle" style="margin:0; font-size:1.35rem;">Chart wird geladen...</h1>
          <div id="chartMeta" class="muted"></div>
        </div>
        <div class="controls-row">
          <button id="btn8h" class="secondary" type="button">Letzte 8 Stunden</button>
          <button id="btn24h" class="secondary" type="button">Letzte 24 Stunden</button>
          <a href="/chart/"><button class="secondary" type="button">Alle Charts</button></a>
          <a href="/admin/charts"><button class="secondary" type="button">Konfiguration</button></a>
        </div>
      </div>

      <div class="controls-row" style="margin-top:0.9rem;">
        <div>
          <label for="dtStart">Startzeit (angezeigter Bereich)</label>
          <input id="dtStart" type="datetime-local" />
        </div>
        <div>
          <label for="dtEnd">Endzeit (angezeigter Bereich)</label>
          <input id="dtEnd" type="datetime-local" />
        </div>
        <div>
          <button id="applyRangeBtn" type="button">Zeitbereich übernehmen</button>
        </div>
      </div>
    </div>

    <div class="card">
      <div class="chart-stage" id="chartStage">
        <div id="svgHost"><div class="muted">Lade SVG-Kurve...</div></div>
        <div id="chartCursorStartLine" class="chart-cursor-line start-line" style="left:0%;">
          <div id="chartCursorStartBadge" class="chart-cursor-badge" title="Linke Zeitmarke im Diagramm verschieben">-</div>
        </div>
        <div id="chartCursorEndLine" class="chart-cursor-line end-line" style="left:100%;">
          <div id="chartCursorEndBadge" class="chart-cursor-badge" title="Rechte Zeitmarke im Diagramm verschieben">-</div>
        </div>
      </div>

      <div class="zoom-actions">
        <button id="zoomInBtn" type="button">Zoom in</button>
        <button id="zoomOutBtn" class="secondary" type="button" disabled>Zoom out</button>
      </div>

      <div id="legendBox" class="legend-grid"></div>
    </div>
  </div>

  <script>
    const chartId = parseInt(window.location.pathname.split("/").filter(Boolean).pop(), 10);
    const svgHost = document.getElementById("svgHost");
    const chartStage = document.getElementById("chartStage");
    const chartCursorStartLine = document.getElementById("chartCursorStartLine");
    const chartCursorStartBadge = document.getElementById("chartCursorStartBadge");
    const chartCursorEndLine = document.getElementById("chartCursorEndLine");
    const chartCursorEndBadge = document.getElementById("chartCursorEndBadge");
    const legendBox = document.getElementById("legendBox");
    const dtStart = document.getElementById("dtStart");
    const dtEnd = document.getElementById("dtEnd");
    const zoomInBtn = document.getElementById("zoomInBtn");
    const zoomOutBtn = document.getElementById("zoomOutBtn");

    let chartConfig = null;
    let tagIds = [];
    let initialStartMs = 0;
    let initialEndMs = 1;
    let windowStartMs = 0;
    let windowEndMs = 1;
    let ratioStart = 0.0;
    let ratioEnd = 1.0;
    let seriesPoints = {}; // tag_id -> [{ts, val}]
    let tagNames = {};     // tag_id -> name
    let tagUnits = {};     // tag_id -> unit

    const SERIES_PALETTE = [
      "#89b4fa",
      "#a6e3a1",
      "#f9e2af",
      "#f38ba8",
      "#cba6f7",
      "#94e2d5",
    ];

    function getSeriesColor(tagId, index) {
      const paletteColor = SERIES_PALETTE[index % SERIES_PALETTE.length];
      const svgEl = svgHost.querySelector("svg");
      if (svgEl) {
        const displayName = tagNames[tagId];
        if (displayName) {
          const texts = [...svgEl.querySelectorAll("text")];
          const match = texts.find((t) => t.textContent && t.textContent.trim() === displayName);
          if (match) {
            const x = parseFloat(match.getAttribute("x"));
            const y = parseFloat(match.getAttribute("y"));
            const rects = [...svgEl.querySelectorAll("rect")];
            const legRect = rects.find((r) => {
              const rx = parseFloat(r.getAttribute("x"));
              const ry = parseFloat(r.getAttribute("y"));
              return Number.isFinite(rx) && Number.isFinite(ry) &&
                     Math.abs(ry - (y - 4)) < 3 && rx < x && (x - rx) < 40;
            });
            if (legRect && legRect.getAttribute("fill")) {
              return legRect.getAttribute("fill");
            }
          }
        }
      }
      return paletteColor;
    }

    function escapeHtml(value) {
      return String(value ?? "")
        .replaceAll("&", "&amp;")
        .replaceAll("<", "&lt;")
        .replaceAll(">", "&gt;")
        .replaceAll('"', "&quot;");
    }

    function toLocalInputVal(ms) {
      const d = new Date(ms - new Date().getTimezoneOffset() * 60000);
      return d.toISOString().slice(0, 16);
    }

    function fromLocalInputVal(val) {
      const t = Date.parse(val);
      return Number.isNaN(t) ? null : t;
    }

    function fmtShortTime(ms) {
      return new Date(ms).toLocaleTimeString("de-DE", { hour12: false });
    }

    function valueAtTimestamp(points, ts) {
      if (!Array.isArray(points) || points.length === 0) return "-";
      let chosen = null;
      for (const p of points) {
        if (p.ts <= ts) chosen = p.val;
        else break;
      }
      if (chosen === null) chosen = points[0].val;
      return typeof chosen === "number" ? chosen.toFixed(1).replace(/\.?0+$/, "") : String(chosen);
    }

    function formatValueWithUnit(rawValStr, unit) {
      if (rawValStr === "-" || !unit) return rawValStr;
      return `${rawValStr} ${unit}`;
    }

    function updateChartMeta() {
      if (!chartConfig) return;
      const labels = tagIds.map((id) => {
        const base = tagNames[id] ? `${tagNames[id]} (#${id})` : `Tag #${id}`;
        const unit = tagUnits[id];
        return unit ? `${base} [${unit}]` : base;
      });
      document.getElementById("chartMeta").textContent =
        `Chart #${chartConfig.id} · ${labels.join(", ")}`;
    }

    function clientXToPlotRatio(clientX, metrics) {
      const svgEl = svgHost.querySelector("svg");
      const fallbackRect = svgEl ? svgEl.getBoundingClientRect() : chartStage.getBoundingClientRect();
      const widthPx = Math.max(1, fallbackRect.width);

      let leftPx = fallbackRect.left;
      let plotWidthPx = widthPx;

      if (
        svgEl &&
        Number.isFinite(metrics.minX) &&
        Number.isFinite(metrics.maxX) &&
        metrics.maxX > metrics.minX &&
        metrics.vbWidth > 0
      ) {
        leftPx = fallbackRect.left + (metrics.minX / metrics.vbWidth) * widthPx;
        plotWidthPx = Math.max(1, ((metrics.maxX - metrics.minX) / metrics.vbWidth) * widthPx);
      }

      return Math.min(1, Math.max(0, (clientX - leftPx) / plotWidthPx));
    }

    function applyRatioFromPointer(r, isStart) {
      if (isStart) {
        ratioStart = Math.min(r, ratioEnd - 0.01);
      } else {
        ratioEnd = Math.max(r, ratioStart + 0.01);
      }
      syncCursorUi();
    }

    function attachChartBadgeDrag(badgeEl, isStart) {
      let dragging = false;
      badgeEl.addEventListener("pointerdown", (e) => {
        e.preventDefault();
        e.stopPropagation();
        dragging = true;
        badgeEl.setPointerCapture(e.pointerId);
      });
      badgeEl.addEventListener("pointermove", (e) => {
        if (!dragging) return;
        const metrics = getPlotMetrics();
        const r = clientXToPlotRatio(e.clientX, metrics);
        applyRatioFromPointer(r, isStart);
      });
      const stopDrag = (e) => {
        if (!dragging) return;
        dragging = false;
        if (e && e.pointerId !== undefined && badgeEl.hasPointerCapture(e.pointerId)) {
          badgeEl.releasePointerCapture(e.pointerId);
        }
      };
      badgeEl.addEventListener("pointerup", stopDrag);
      badgeEl.addEventListener("pointercancel", stopDrag);
    }

    function renderLegend(startMomentTs, endMomentTs) {
      legendBox.innerHTML = "";
      tagIds.forEach((id, idx) => {
        const displayName = tagNames[id] || `Tag #${id}`;
        const unit = tagUnits[id] || "";
        const seriesColor = getSeriesColor(id, idx);
        const startValStr = formatValueWithUnit(
          valueAtTimestamp(seriesPoints[id], startMomentTs),
          unit
        );
        const endValStr = formatValueWithUnit(
          valueAtTimestamp(seriesPoints[id], endMomentTs),
          unit
        );
        const card = document.createElement("div");
        card.className = "legend-item";
        card.innerHTML = `
          <div>
            <strong style="color:${escapeHtml(seriesColor)};">${escapeHtml(displayName)}</strong>
            <div class="muted">Tag #${id}${unit ? ` · [${escapeHtml(unit)}]` : ""}</div>
          </div>
          <div class="legend-values">
            <div class="legend-val-box">
              <span class="legend-val-caption" style="color:var(--start-col);">Links</span>
              <span class="legend-val-start">${escapeHtml(startValStr)}</span>
            </div>
            <div class="legend-val-box">
              <span class="legend-val-caption" style="color:var(--end-col);">Rechts</span>
              <span class="legend-val-end">${escapeHtml(endValStr)}</span>
            </div>
          </div>
        `;
        legendBox.appendChild(card);
      });
    }

    function getPlotMetrics() {
      const svgEl = svgHost.querySelector("svg");
      let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
      let vbWidth = 0, vbHeight = 0, rectHeight = 0;

      if (svgEl) {
        const vb = svgEl.viewBox && svgEl.viewBox.baseVal;
        const rect = svgEl.getBoundingClientRect();
        rectHeight = rect.height;
        const plotLines = [...svgEl.querySelectorAll("line")];
        if (vb && vb.width > 0 && vb.height > 0 && plotLines.length > 0) {
          vbWidth = vb.width;
          vbHeight = vb.height;
          for (const ln of plotLines) {
            const x1 = parseFloat(ln.getAttribute("x1"));
            const x2 = parseFloat(ln.getAttribute("x2"));
            const y1 = parseFloat(ln.getAttribute("y1"));
            const y2 = parseFloat(ln.getAttribute("y2"));
            if (Number.isFinite(x1) && Number.isFinite(x2) && Math.abs(x2 - x1) > 20) {
              minX = Math.min(minX, x1, x2);
              maxX = Math.max(maxX, x1, x2);
            }
            if (Number.isFinite(y1) && Number.isFinite(y2)) {
              minY = Math.min(minY, y1, y2);
              maxY = Math.max(maxY, y1, y2);
            }
          }
        }
      }

      return { minX, maxX, minY, maxY, vbWidth, vbHeight, rectHeight };
    }

    function positionSingleCursor(lineEl, badgeEl, ratio, momentMs, metrics) {
      let leftPct = ratio * 100;
      let topPx = 0;
      let bottomPx = 0;

      if (Number.isFinite(metrics.minX) && metrics.maxX > metrics.minX && metrics.vbWidth > 0) {
        const svgX = metrics.minX + ratio * (metrics.maxX - metrics.minX);
        leftPct = (svgX / metrics.vbWidth) * 100;
      }
      if (Number.isFinite(metrics.minY) && metrics.maxY > metrics.minY && metrics.vbHeight > 0) {
        topPx = (metrics.minY / metrics.vbHeight) * metrics.rectHeight;
        bottomPx = Math.max(0, metrics.rectHeight - (metrics.maxY / metrics.vbHeight) * metrics.rectHeight);
      }

      lineEl.style.left = `${leftPct}%`;
      lineEl.style.top = `${topPx}px`;
      lineEl.style.bottom = `${bottomPx}px`;
      badgeEl.textContent = fmtShortTime(momentMs);

      if (leftPct > 82) {
        badgeEl.style.left = "auto";
        badgeEl.style.right = "6px";
      } else {
        badgeEl.style.left = "6px";
        badgeEl.style.right = "auto";
      }
    }

    function positionCursorOverlays(sMs, eMs) {
      const metrics = getPlotMetrics();
      positionSingleCursor(chartCursorStartLine, chartCursorStartBadge, ratioStart, sMs, metrics);
      positionSingleCursor(chartCursorEndLine, chartCursorEndBadge, ratioEnd, eMs, metrics);
    }

    function getCursorTimestamps() {
      const span = Math.max(1, windowEndMs - windowStartMs);
      const sMs = Math.round(windowStartMs + ratioStart * span);
      const eMs = Math.round(windowStartMs + ratioEnd * span);
      return { sMs, eMs };
    }

    function updateZoomButtonsState() {
      const hasSubSelection = ratioEnd - ratioStart < 0.999;
      zoomInBtn.disabled = !hasSubSelection;
      const isZoomedOutFromInitial =
        windowStartMs !== initialStartMs || windowEndMs !== initialEndMs;
      zoomOutBtn.disabled = !isZoomedOutFromInitial;
    }

    function syncCursorUi() {
      const { sMs, eMs } = getCursorTimestamps();
      updateZoomButtonsState();
      positionCursorOverlays(sMs, eMs);
      renderLegend(sMs, eMs);
    }

    async function loadTagNames() {
      const plcResp = await fetch("/api/plcs", { credentials: "same-origin" });
      if (!plcResp.ok) return;
      const plcs = await plcResp.json();
      const nameMap = {};
      const unitMap = {};
      for (const plc of plcs) {
        const tResp = await fetch(`/api/plcs/${plc.id}/tags`, { credentials: "same-origin" });
        if (!tResp.ok) continue;
        const tags = await tResp.json();
        for (const t of tags) {
          nameMap[t.id] = t.name;
          unitMap[t.id] = typeof t.unit === "string" ? t.unit.trim() : "";
        }
      }
      tagNames = nameMap;
      tagUnits = unitMap;
      updateChartMeta();
      const { sMs, eMs } = getCursorTimestamps();
      renderLegend(sMs, eMs);
    }

    async function loadSeriesJson(startMs, endMs) {
      for (const id of tagIds) {
        const r = await fetch(`/api/tags/${id}/history?start_ms=${startMs}&end_ms=${endMs}&format=json`, {
          credentials: "same-origin",
        });
        if (r.ok) {
          seriesPoints[id] = await r.json();
        }
      }
      const { sMs, eMs } = getCursorTimestamps();
      renderLegend(sMs, eMs);
    }

    async function loadSvgChart(startMs, endMs) {
      if (tagIds.length === 0) return;
      const q = `/api/tags/history?tag_ids=${encodeURIComponent(tagIds.join(","))}&start_ms=${startMs}&end_ms=${endMs}`;
      const resp = await fetch(q, { credentials: "same-origin" });
      if (resp.status === 401) {
        window.location.href = "/admin";
        return;
      }
      if (!resp.ok) {
        svgHost.innerHTML = `<div class="muted">SVG konnte nicht geladen werden (${resp.status}).</div>`;
        return;
      }
      svgHost.innerHTML = await resp.text();
      syncCursorUi();
      await loadSeriesJson(startMs, endMs);
    }

    function applyVisibleWindow(startMs, endMs, isInitialRange = false) {
      if (isInitialRange) {
        initialStartMs = startMs;
        initialEndMs = endMs;
      }
      windowStartMs = startMs;
      windowEndMs = endMs;
      ratioStart = 0.0;
      ratioEnd = 1.0;
      dtStart.value = toLocalInputVal(windowStartMs);
      dtEnd.value = toLocalInputVal(windowEndMs);
      syncCursorUi();
      loadSvgChart(windowStartMs, windowEndMs);
    }

    function setHoursPreset(hours) {
      const now = Date.now();
      applyVisibleWindow(now - hours * 3600 * 1000, now, true);
    }

    attachChartBadgeDrag(chartCursorStartBadge, true);
    attachChartBadgeDrag(chartCursorEndBadge, false);
    window.addEventListener("resize", syncCursorUi);

    zoomInBtn.addEventListener("click", () => {
      const { sMs, eMs } = getCursorTimestamps();
      if (eMs > sMs) {
        applyVisibleWindow(sMs, eMs, false);
      }
    });

    zoomOutBtn.addEventListener("click", () => {
      if (initialEndMs > initialStartMs) {
        applyVisibleWindow(initialStartMs, initialEndMs, false);
      }
    });

    document.getElementById("btn8h").addEventListener("click", () => setHoursPreset(8));
    document.getElementById("btn24h").addEventListener("click", () => setHoursPreset(24));
    document.getElementById("applyRangeBtn").addEventListener("click", () => {
      const s = fromLocalInputVal(dtStart.value);
      const e = fromLocalInputVal(dtEnd.value);
      if (!s || !e || e <= s) return;
      applyVisibleWindow(s, e, true);
    });

    (async function init() {
      const resp = await fetch(`/api/charts/${chartId}`, { credentials: "same-origin" });
      if (resp.status === 401) {
        window.location.href = "/admin";
        return;
      }
      if (!resp.ok) {
        document.getElementById("chartTitle").textContent = "Chart nicht gefunden";
        return;
      }
      chartConfig = await resp.json();
      document.getElementById("chartTitle").textContent = chartConfig.title;
      document.title = chartConfig.title + " – Chart";
      try { tagIds = JSON.parse(chartConfig.tag_ids_json) || []; } catch (_) { tagIds = []; }
      updateChartMeta();
      await loadTagNames();
      setHoursPreset(chartConfig.default_range_hours || 8);
    })();
  </script>
</body>
</html>"##.to_string())
}

/// Übersicht und Verlinkung aller konfigurierten Charts (`GET /chart/`).
pub(crate) async fn charts_overview_page() -> Html<String> {
    with_live_notification_listener(r##"<!-- html -->
    <!doctype html>
<html lang="de">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Charts – Übersicht</title>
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
    .wrap { max-width: 1120px; margin: 1.5rem auto 3rem; padding: 0 1rem; }
    header {
      display: flex;
      justify-content: space-between;
      align-items: center;
      flex-wrap: wrap;
      gap: 1rem;
      margin-bottom: 1.25rem;
    }
    .grid {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(400px, 1fr));
      gap: 1rem;
    }
    .card {
      background: var(--panel);
      border: 1px solid var(--border);
      border-radius: 10px;
      padding: 1rem;
      display: flex;
      flex-direction: column;
      justify-content: space-between;
      gap: 0.75rem;
    }
    .card h2 { margin: 0; font-size: 1.05rem; }
    .muted { color: var(--muted); font-size: 0.86rem; }
    a.btn {
      display: inline-block;
      background: var(--accent);
      color: #082f49;
      text-decoration: none;
      padding: 0.45rem 0.8rem;
      border-radius: 6px;
      font-weight: 600;
      font-size: 0.9rem;
    }
    a.btn.secondary {
      background: #334155;
      color: var(--text);
    }
  </style>
</head>
<body>
  <div class="wrap">
    <header>
      <div>
        <h1 style="margin:0;">Konfigurierte Charts</h1>
        <div class="muted">Auswahl einer Chart-Ansicht</div>
      </div>
      <div style="display:flex; gap:0.5rem;">
        <a class="btn secondary" href="/dashboard/">Dashboards</a>
        <a class="btn secondary" href="/admin/charts">Admin / Konfiguration</a>
      </div>
    </header>
    <div id="chartsGrid" class="grid">
      <div class="muted">Lade Charts...</div>
    </div>
  </div>

  <script>
    const chartsGrid = document.getElementById("chartsGrid");

    (async function init() {
      const resp = await fetch("/api/charts", { credentials: "same-origin" });
      if (resp.status === 401) {
        window.location.href = "/admin";
        return;
      }
      if (!resp.ok) {
        chartsGrid.innerHTML = `<div class="muted">Charts konnten nicht geladen werden (${resp.status}).</div>`;
        return;
      }
      const charts = await resp.json();
      chartsGrid.innerHTML = "";
      if (!Array.isArray(charts) || charts.length === 0) {
        chartsGrid.innerHTML = `<div class="muted">Noch keine Charts konfiguriert.</div>`;
        return;
      }
      for (const c of charts) {
        let count = 0;
        try {
          const arr = JSON.parse(c.tag_ids_json);
          if (Array.isArray(arr)) count = arr.length;
        } catch (_) {}
        const card = document.createElement("div");
        card.className = "card";
        card.innerHTML = `
          <div>
            <h2>${c.title}</h2>
            <div class="muted">Chart #${c.id} · ${count} Tag(s) · Standard: ${c.default_range_hours} h</div>
          </div>
          <div>
            <a class="btn" href="/chart/${c.id}">Chart öffnen</a>
          </div>
        `;
        chartsGrid.appendChild(card);
      }
    })();
  </script>
</body>
</html>"##.to_string())
}
