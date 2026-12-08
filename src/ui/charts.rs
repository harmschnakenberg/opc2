use super::render_admin_page;
use axum::response::Html;

/// Liefert die Admin-Seite zur Parametrierung von Charts (`GET /admin/charts`).
pub(crate) async fn charts_admin_page() -> Html<String> {
    let main_html = r##"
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
              <input id="chartTitle" required placeholder="z. B. Kessel Temperaturen" />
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

    let page_script = r##"
      const chartsBody = document.getElementById("chartsBody");
      const chartForm = document.getElementById("chartForm");
      const editChartId = document.getElementById("editChartId");
      const chartFormTitle = document.getElementById("chartFormTitle");
      const cancelEditChartBtn = document.getElementById("cancelEditChartBtn");
      const chartTagPicker = document.getElementById("chartTagPicker");

      let availableTags = []; // [{ id, name, data_type, plcName }]
      let tagNameById = {};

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
          showStatus("Charts konnten nicht geladen werden (" + resp.status + ").", true);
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
    Html(r##"<!doctype html>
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
    .slider-track-wrap {
      position: relative;
      height: 36px;
      background: var(--panel-2);
      border: 1px solid var(--border);
      border-radius: 8px;
      margin-top: 0.4rem;
      user-select: none;
    }
    .slider-range-bar {
      position: absolute;
      top: 0;
      bottom: 0;
      background: rgba(56, 189, 248, 0.22);
      border-top: 2px solid var(--accent);
      border-bottom: 2px solid var(--accent);
    }
    .slider-thumb {
      position: absolute;
      top: 50%;
      width: 16px;
      height: 26px;
      margin-left: -8px;
      margin-top: -13px;
      border-radius: 4px;
      background: var(--accent);
      border: 2px solid #fff;
      cursor: ew-resize;
      touch-action: none;
    }
    .slider-labels {
      display: flex;
      justify-content: space-between;
      font-size: 0.84rem;
      color: var(--muted);
      margin-top: 0.35rem;
      font-family: monospace;
    }
    .legend-grid {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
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
    }
    .legend-val { font-family: monospace; font-size: 1.05rem; font-weight: 700; color: var(--accent); }
    .muted { color: var(--muted); font-size: 0.88rem; }
    #svgHost { width: 100%; overflow-x: auto; }
    #svgHost svg { width: 100%; height: auto; display: block; border-radius: 8px; }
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
          <a href="/admin/charts"><button class="secondary" type="button">Konfiguration</button></a>
        </div>
      </div>

      <div class="controls-row" style="margin-top:0.9rem;">
        <div>
          <label for="dtStart">Startzeit (UTC/Lokal)</label>
          <input id="dtStart" type="datetime-local" />
        </div>
        <div>
          <label for="dtEnd">Endzeit (UTC/Lokal)</label>
          <input id="dtEnd" type="datetime-local" />
        </div>
        <div>
          <button id="applyRangeBtn" type="button">Zeitbereich übernehmen</button>
        </div>
      </div>
    </div>

    <div class="card">
      <div id="svgHost"><div class="muted">Lade SVG-Kurve...</div></div>

      <div style="margin-top:1rem;">
        <div style="display:flex; justify-content:space-between; align-items:center;">
          <span class="muted">X-Achsen-Slider (mit Maus verschiebbar: Start &amp; Ende / Momentanwert-Position)</span>
          <span id="momentTsLabel" class="muted" style="font-family:monospace;"></span>
        </div>
        <div id="sliderTrack" class="slider-track-wrap">
          <div id="sliderRangeBar" class="slider-range-bar"></div>
          <div id="thumbStart" class="slider-thumb" title="Startzeit verschieben"></div>
          <div id="thumbEnd" class="slider-thumb" title="Endzeit / Momentanwert verschieben"></div>
        </div>
        <div class="slider-labels">
          <span id="sliderStartLabel">Start: -</span>
          <span id="sliderEndLabel">Ende: -</span>
        </div>
      </div>

      <div id="legendBox" class="legend-grid"></div>
    </div>
  </div>

  <script>
    const chartId = parseInt(window.location.pathname.split("/").filter(Boolean).pop(), 10);
    const svgHost = document.getElementById("svgHost");
    const legendBox = document.getElementById("legendBox");
    const dtStart = document.getElementById("dtStart");
    const dtEnd = document.getElementById("dtEnd");
    const sliderTrack = document.getElementById("sliderTrack");
    const sliderRangeBar = document.getElementById("sliderRangeBar");
    const thumbStart = document.getElementById("thumbStart");
    const thumbEnd = document.getElementById("thumbEnd");

    let tagIds = [];
    let windowStartMs = 0;
    let windowEndMs = 1;
    let ratioStart = 0.0;
    let ratioEnd = 1.0;
    let seriesPoints = {}; // tag_id -> [{ts, val}]
    let tagNames = {};   // tag_id -> name

    function toLocalInputVal(ms) {
      const d = new Date(ms - new Date().getTimezoneOffset() * 60000);
      return d.toISOString().slice(0, 16);
    }

    function fromLocalInputVal(val) {
      const t = Date.parse(val);
      return Number.isNaN(t) ? null : t;
    }

    function fmtTime(ms) {
      return new Date(ms).toLocaleString("de-DE", { hour12: false });
    }

    function valueAtTimestamp(points, ts) {
      if (!Array.isArray(points) || points.length === 0) return "-";
      let chosen = null;
      for (const p of points) {
        if (p.ts <= ts) chosen = p.val;
        else break;
      }
      if (chosen === null) chosen = points[0].val;
      return typeof chosen === "number" ? chosen.toFixed(3).replace(/\.?0+$/, "") : String(chosen);
    }

    function renderLegend(momentTs) {
      legendBox.innerHTML = "";
      for (const id of tagIds) {
        const name = tagNames[id] || `Tag #${id}`;
        const valStr = valueAtTimestamp(seriesPoints[id], momentTs);
        const card = document.createElement("div");
        card.className = "legend-item";
        card.innerHTML = `
          <div>
            <strong>${name}</strong>
            <div class="muted">Tag #${id}</div>
          </div>
          <div class="legend-val">${valStr}</div>
        `;
        legendBox.appendChild(card);
      }
    }

    function syncSlidersUi() {
      sliderRangeBar.style.left = (ratioStart * 100) + "%";
      sliderRangeBar.style.width = ((ratioEnd - ratioStart) * 100) + "%";
      thumbStart.style.left = (ratioStart * 100) + "%";
      thumbEnd.style.left = (ratioEnd * 100) + "%";

      const span = Math.max(1, windowEndMs - windowStartMs);
      const sMs = Math.round(windowStartMs + ratioStart * span);
      const eMs = Math.round(windowStartMs + ratioEnd * span);
      document.getElementById("sliderStartLabel").textContent = "Start: " + fmtTime(sMs);
      document.getElementById("sliderEndLabel").textContent = "Ende: " + fmtTime(eMs);
      document.getElementById("momentTsLabel").textContent = "Momentanwert @ " + fmtTime(eMs);
      renderLegend(eMs);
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
      const span = Math.max(1, windowEndMs - windowStartMs);
      const eMs = Math.round(windowStartMs + ratioEnd * span);
      renderLegend(eMs);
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
      await loadSeriesJson(startMs, endMs);
    }

    function setHoursPreset(hours) {
      const now = Date.now();
      windowEndMs = now;
      windowStartMs = now - hours * 3600 * 1000;
      ratioStart = 0.0;
      ratioEnd = 1.0;
      dtStart.value = toLocalInputVal(windowStartMs);
      dtEnd.value = toLocalInputVal(windowEndMs);
      syncSlidersUi();
      loadSvgChart(windowStartMs, windowEndMs);
    }

    function attachDrag(thumb, isStart) {
      let dragging = false;
      thumb.addEventListener("pointerdown", (e) => {
        dragging = true;
        thumb.setPointerCapture(e.pointerId);
      });
      thumb.addEventListener("pointermove", (e) => {
        if (!dragging) return;
        const rect = sliderTrack.getBoundingClientRect();
        const r = Math.min(1, Math.max(0, (e.clientX - rect.left) / Math.max(1, rect.width)));
        if (isStart) {
          ratioStart = Math.min(r, ratioEnd - 0.01);
        } else {
          ratioEnd = Math.max(r, ratioStart + 0.01);
        }
        syncSlidersUi();
      });
      thumb.addEventListener("pointerup", () => {
        if (!dragging) return;
        dragging = false;
        const span = Math.max(1, windowEndMs - windowStartMs);
        const sMs = Math.round(windowStartMs + ratioStart * span);
        const eMs = Math.round(windowStartMs + ratioEnd * span);
        loadSvgChart(sMs, eMs);
      });
    }

    attachDrag(thumbStart, true);
    attachDrag(thumbEnd, false);

    document.getElementById("btn8h").addEventListener("click", () => setHoursPreset(8));
    document.getElementById("btn24h").addEventListener("click", () => setHoursPreset(24));
    document.getElementById("applyRangeBtn").addEventListener("click", () => {
      const s = fromLocalInputVal(dtStart.value);
      const e = fromLocalInputVal(dtEnd.value);
      if (!s || !e || e <= s) return;
      windowStartMs = s;
      windowEndMs = e;
      ratioStart = 0.0;
      ratioEnd = 1.0;
      syncSlidersUi();
      loadSvgChart(windowStartMs, windowEndMs);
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
      const cfg = await resp.json();
      document.getElementById("chartTitle").textContent = cfg.title;
      document.title = cfg.title + " – Chart";
      try { tagIds = JSON.parse(cfg.tag_ids_json) || []; } catch (_) { tagIds = []; }
      document.getElementById("chartMeta").textContent = `Chart #${cfg.id} · Tags: ${tagIds.join(", ")}`;
      setHoursPreset(cfg.default_range_hours || 8);
    })();
  </script>
</body>
</html>"##.to_string())
}

/// Übersicht und Verlinkung aller konfigurierten Charts (`GET /chart/`).
pub(crate) async fn charts_overview_page() -> Html<String> {
    Html(r##"<!doctype html>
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
      grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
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
