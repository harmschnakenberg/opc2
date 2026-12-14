use super::{render_admin_page, with_live_notification_listener};
use axum::response::Html;

/// Admin-Seite zur Parametrierung von Grid-Dashboards (`GET /admin/dashboards`).
pub(crate) async fn dashboards_admin_page() -> Html<String> {
    let main_html = r##"<!-- html -->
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

          <div style="display:flex; justify-content:space-between; align-items:center; margin-top:0.75rem; margin-bottom:0.4rem;">
            <h2 id="widgetEditorTitle" style="margin:0;">Widget hinzufügen</h2>
            <button id="cancelEditWidgetBtn" class="secondary small hidden" type="button">Widget-Bearbeitung abbrechen</button>
          </div>
          <input id="editWidgetIndex" type="hidden" />

          <div class="grid-3">
            <div>
              <label for="wTitle">Widget-Titel</label>
              <input id="wTitle" placeholder="z. B. Kondensationsdruck" />
            </div>
            <div>
              <label for="wType">Widget-Typ</label>
              <select id="wType">
                <option value="gauge" selected>Gauge (Tacho/Skala)</option>
                <option value="value">Numerischer Wert</option>
                <option value="indicator">Leuchtmelder (Bool)</option>
              </select>    
            </div>
            <div>
              <label for="wTagSelect">Haupt-Tag (nach Name)</label>
              <select id="wTagSelect" style="margin-bottom:0;"></select>
            </div>
            <div>
              <label for="wUnit">Einheit</label>
              <input id="wUnit" placeholder="z. B. bar, °C" />
            </div>
          </div>
          
          <div id="indicatorOnlyFields" class="grid-3 hidden" style="margin-top:0.25rem;">
            <div>
              <label for="wTrueLabel">Text bei TRUE (EIN)</label>
              <input id="wTrueLabel" placeholder="z. B. EIN / AKTIV" />
            </div>
            <div>
              <label for="wFalseLabel">Text bei FALSE (AUS)</label>
              <input id="wFalseLabel" placeholder="z. B. AUS / INAKTIV" />
            </div>
            <div style="display:flex; align-items:center; gap:0.5rem; padding-top:1.2rem;">
              <input id="wInvertBool" type="checkbox" style="width:auto; margin:0;" />
              <label for="wInvertBool" style="margin:0; color:var(--text);">Logik invertieren (TRUE = Alarm/AUS)</label>
            </div>
          </div>

          <div id="gaugeOnlyFields" style="margin-top:0.25rem;">
            <div class="grid-2">
              <div>
                <label for="wMin">Min (Skalenanfang)</label>
                <input id="wMin" type="number" step="any" value="0" />
              </div>
              <div>
                <label for="wMax">Max (Skalenende)</label>
                <input id="wMax" type="number" step="any" value="100" />
              </div>
            </div>

            <div class="grid-2">
              <div>
                <label for="wLowTagSelect">Low-Grenzwert Quelle (rot &lt; Low)</label>
                <select id="wLowTagSelect"></select>
                <div id="wLowFixedWrap">
                  <label for="wLow">Fester Low-Wert (optional)</label>
                  <input id="wLow" type="number" step="any" placeholder="z. B. 10" />
                </div>
              </div>
              <div>
                <label for="wHighTagSelect">High-Grenzwert Quelle (rot &gt; High)</label>
                <select id="wHighTagSelect"></select>
                <div id="wHighFixedWrap">
                  <label for="wHigh">Fester High-Wert (optional)</label>
                  <input id="wHigh" type="number" step="any" placeholder="z. B. 85" />
                </div>
              </div>
            </div>
          </div>

          <button id="saveWidgetBtn" class="secondary small" type="button" style="margin-bottom:0.9rem;">+ Widget zur Liste hinzufügen</button>

          <table>
            <thead>
              <tr>
                <th>Titel</th>
                <th>Typ</th>
                <th>Tag</th>
                <th>Bereich / Grenzwerte</th>
                <th>Einheit</th>
                <th>Aktionen</th>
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
      const wLowTagSelect = document.getElementById("wLowTagSelect");
      const wHighTagSelect = document.getElementById("wHighTagSelect");
      const wLowFixedWrap = document.getElementById("wLowFixedWrap");
      const wHighFixedWrap = document.getElementById("wHighFixedWrap");
      const wTypeSelect = document.getElementById("wType");
      const gaugeOnlyFields = document.getElementById("gaugeOnlyFields");
      const indicatorOnlyFields = document.getElementById("indicatorOnlyFields");
      const editWidgetIndex = document.getElementById("editWidgetIndex");
      const widgetEditorTitle = document.getElementById("widgetEditorTitle");
      const saveWidgetBtn = document.getElementById("saveWidgetBtn");
      const cancelEditWidgetBtn = document.getElementById("cancelEditWidgetBtn");

      let draftWidgets = [];
      let dashTagNameById = {};
      let dashTagUnitById = {};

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

      function syncWidgetTypeFields() {
        const isGauge = wTypeSelect.value === "gauge";
        const isIndicator = wTypeSelect.value === "indicator";
        gaugeOnlyFields.classList.toggle("hidden", !isGauge);
        indicatorOnlyFields.classList.toggle("hidden", !isIndicator);
        if (isGauge) syncLimitSourceFields();
      }

      function syncLimitSourceFields() {
        wLowFixedWrap.classList.toggle("hidden", wLowTagSelect.value !== "");
        wHighFixedWrap.classList.toggle("hidden", wHighTagSelect.value !== "");
      }

      function syncWidgetTypeFields() {
        const isGauge = wTypeSelect.value === "gauge";
        const isIndicator = wTypeSelect.value === "indicator";
        gaugeOnlyFields.classList.toggle("hidden", !isGauge);
        indicatorOnlyFields.classList.toggle("hidden", !isIndicator);
        if (isGauge) syncLimitSourceFields();
      }

      function resetWidgetEditor() {
        editWidgetIndex.value = "";
        widgetEditorTitle.textContent = "Widget hinzufügen";
        saveWidgetBtn.textContent = "+ Widget zur Liste hinzufügen";
        cancelEditWidgetBtn.classList.add("hidden");
        document.getElementById("wTitle").value = "";
        wTypeSelect.value = "gauge";
        document.getElementById("wUnit").value = "";
        document.getElementById("wMin").value = "0";
        document.getElementById("wMax").value = "100";
        wLowTagSelect.value = "";
        wHighTagSelect.value = "";
        document.getElementById("wLow").value = "";
        document.getElementById("wHigh").value = "";
        document.getElementById("wTrueLabel").value = "";
        document.getElementById("wFalseLabel").value = "";
        document.getElementById("wInvertBool").checked = false;
        syncWidgetTypeFields();      
      }

      function setSelectIfExists(selectEl, val) {
        if (val !== null && val !== undefined && [...selectEl.options].some((o) => o.value === String(val))) {
          selectEl.value = String(val);
        } else {
          selectEl.value = "";
        }
      }

      function startEditWidget(idx) {
        const w = draftWidgets[idx];
        if (!w) return;
        editWidgetIndex.value = String(idx);
        widgetEditorTitle.textContent = `Widget #${idx + 1} bearbeiten`;
        saveWidgetBtn.textContent = "Widget übernehmen";
        cancelEditWidgetBtn.classList.remove("hidden");
        document.getElementById("wTitle").value = w.title || "";
        wTypeSelect.value = w.type || "gauge";
        if (w.tag_id && [...wTagSelect.options].some((o) => o.value === String(w.tag_id))) {
          wTagSelect.value = String(w.tag_id);
        }
        document.getElementById("wUnit").value = w.unit || "";
        document.getElementById("wMin").value = w.min ?? 0;
        document.getElementById("wMax").value = w.max ?? 100;
        setSelectIfExists(wLowTagSelect, w.low_tag_id);
        setSelectIfExists(wHighTagSelect, w.high_tag_id);
        document.getElementById("wLow").value = w.low ?? "";
        document.getElementById("wHigh").value = w.high ?? "";
        document.getElementById("wTrueLabel").value = w.true_label || "";
        document.getElementById("wFalseLabel").value = w.false_label || "";
        document.getElementById("wInvertBool").checked = Boolean(w.invert_bool);
        syncWidgetTypeFields();
      }

      function parseOptionalNum(inputId) {
        const raw = document.getElementById(inputId).value.trim();
        if (raw === "") return null;
        const n = parseFloat(raw);
        return Number.isFinite(n) ? n : null;
      }

      function formatTagName(tagId) {
        return dashTagNameById[tagId] ? `${escapeHtml(dashTagNameById[tagId])} (#${tagId})` : `#${tagId}`;
      }

      function formatWidgetLimits(w) {
        if (w.type === "indicator") {
          const tLbl = w.true_label || "TRUE";
          const fLbl = w.false_label || "FALSE";
          const inv = w.invert_bool ? " · invertiert" : "";
          return `Ein: ${escapeHtml(tLbl)} / Aus: ${escapeHtml(fLbl)}${inv}`;
        }

        if (w.type !== "gauge") return `<span class="muted">–</span>`;
        const min = w.min ?? 0;
        const max = w.max ?? 100;
        let lowPart = "";
        if (w.low_tag_id) {
          lowPart = `, Low: Tag ${formatTagName(w.low_tag_id)}`;
        } else if (w.low !== null && w.low !== undefined) {
          lowPart = `, Low: ${w.low}`;
        }

        let highPart = "";
        if (w.high_tag_id) {
          highPart = `, High: Tag ${formatTagName(w.high_tag_id)}`;
        } else if (w.high !== null && w.high !== undefined) {
          highPart = `, High: ${w.high}`;
        }
        return `${min} .. ${max}${lowPart}${highPart}`;
      }

      async function loadDashAvailableTags() {
        const plcResp = await apiFetch("/api/plcs");
        if (!plcResp.ok) return;
        const plcs = await plcResp.json();
        wTagSelect.innerHTML = "";
        wLowTagSelect.innerHTML = `<option value="">-- Fester Wert / deaktiviert --</option>`;
        wHighTagSelect.innerHTML = `<option value="">-- Fester Wert / deaktiviert --</option>`;
        dashTagNameById = {};
        dashTagUnitById = {};

       for (const plc of plcs) {
          const tResp = await apiFetch(`/api/plcs/${plc.id}/tags`);
          if (!tResp.ok) continue;
          const tags = await tResp.json();
          for (const t of tags) {
            dashTagNameById[t.id] = t.name;
            dashTagUnitById[t.id] = typeof t.unit === "string" ? t.unit.trim() : "";
            const label = `${t.name} (${plc.name}, ${t.data_type})`;
            for (const sel of [wTagSelect, wLowTagSelect, wHighTagSelect]) {
              const opt = document.createElement("option");
              opt.value = String(t.id);
              opt.textContent = label;
              sel.appendChild(opt);
            }
          }
        }
        const initialTagId = parseInt(wTagSelect.value, 10);
        const unitInput = document.getElementById("wUnit");
        if (Number.isFinite(initialTagId) && dashTagUnitById[initialTagId] && !unitInput.value.trim()) {
          unitInput.value = dashTagUnitById[initialTagId];
        }
      }

      function renderDraftWidgets() {
        widgetsPreviewBody.innerHTML = "";
        if (draftWidgets.length === 0) {
          widgetsPreviewBody.innerHTML = `<tr><td colspan="6" class="muted">Noch keine Widgets hinzugefügt.</td></tr>`;
          return;
        }
        draftWidgets.forEach((w, idx) => {
          const tr = document.createElement("tr");
          tr.innerHTML = `
            <td>${escapeHtml(w.title || dashTagNameById[w.tag_id] || ("Tag #" + w.tag_id))}</td>
            <td><code>${escapeHtml(w.type)}</code></td>
            <td>${formatTagName(w.tag_id)}</td>
            <td>${formatWidgetLimits(w)}</td>
            <td>${escapeHtml(w.unit || "")}</td>
            <td class="actions">
              <button class="secondary small" type="button" data-edit-w="${idx}">Bearbeiten</button>
              <button class="danger" type="button" data-rm="${idx}">Entfernen</button>
            </td>
          `;
          tr.querySelector("button[data-edit-w]").addEventListener("click", () => startEditWidget(idx));
          tr.querySelector("button[data-rm]").addEventListener("click", () => {
            draftWidgets.splice(idx, 1);
            if (editWidgetIndex.value === String(idx)) {
              resetWidgetEditor();
            }
            renderDraftWidgets();
          });
          widgetsPreviewBody.appendChild(tr);
        });
        applyChartDashboardRolePermissions();
      }

      function resetDashboardForm() {
        dashboardForm.reset();
        editDashId.value = "";
        draftWidgets = [];
        dashFormTitle.textContent = "Neues Dashboard anlegen";
        cancelEditDashBtn.classList.add("hidden");
        resetWidgetEditor();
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
        resetWidgetEditor();
        renderDraftWidgets();
      }

      wTypeSelect.addEventListener("change", syncWidgetTypeFields);
      wLowTagSelect.addEventListener("change", syncLimitSourceFields);
      wHighTagSelect.addEventListener("change", syncLimitSourceFields);
      cancelEditWidgetBtn.addEventListener("click", resetWidgetEditor);
      wTagSelect.addEventListener("change", () => {
        const tagId = parseInt(wTagSelect.value, 10);
        const unitInput = document.getElementById("wUnit");
        if (Number.isFinite(tagId) && dashTagUnitById[tagId] && !editWidgetIndex.value) {
          unitInput.value = dashTagUnitById[tagId];
        }
      });


      saveWidgetBtn.addEventListener("click", () => {
        clearStatus();
        const tagId = parseInt(wTagSelect.value, 10);
        if (!Number.isFinite(tagId) || tagId <= 0) {
          showStatus("Bitte einen gültigen Tag für das Widget auswählen.", true);
          return;
        }
        const type = wTypeSelect.value;
        const min = type === "gauge" ? (parseOptionalNum("wMin") ?? 0) : 0;
        const max = type === "gauge" ? (parseOptionalNum("wMax") ?? 100) : 100;
        const lowTagId = type === "gauge" && wLowTagSelect.value ? parseInt(wLowTagSelect.value, 10) : null;
        const highTagId = type === "gauge" && wHighTagSelect.value ? parseInt(wHighTagSelect.value, 10) : null;
        const low = type === "gauge" && !lowTagId ? parseOptionalNum("wLow") : null;
        const high = type === "gauge" && !highTagId ? parseOptionalNum("wHigh") : null;
        const isIndicator = type === "indicator";
        const trueLabel = isIndicator ? document.getElementById("wTrueLabel").value.trim() : "";
        const falseLabel = isIndicator ? document.getElementById("wFalseLabel").value.trim() : "";
        const invertBool = isIndicator ? document.getElementById("wInvertBool").checked : false;

        if (type === "gauge" && max <= min) {
          showStatus("Bei einem Gauge muss Max größer als Min sein.", true);
          return;
        }
        if (low !== null && high !== null && low > high) {
          showStatus("Low darf nicht größer als High sein.", true);
          return;
        }

        const existingIdx = parseInt(editWidgetIndex.value, 10);
        const existingId = Number.isInteger(existingIdx) && draftWidgets[existingIdx]
          ? draftWidgets[existingIdx].id
          : ("w_" + Date.now() + "_" + Math.floor(Math.random() * 1000));

        const widgetObj = {
          id: existingId,
          title: document.getElementById("wTitle").value.trim() || dashTagNameById[tagId] || `Tag #${tagId}`,
          type,
          tag_id: tagId,
          min,
          max,
          low,
          low_tag_id: lowTagId,
          high,
          high_tag_id: highTagId,
          unit: document.getElementById("wUnit").value.trim(),
          true_label: trueLabel || null,
          false_label: falseLabel || null,
          invert_bool: invertBool,
        };

        if (Number.isInteger(existingIdx) && existingIdx >= 0 && existingIdx < draftWidgets.length) {
          draftWidgets[existingIdx] = widgetObj;
          showStatus("Widget aktualisiert.");
        } else {
          draftWidgets.push(widgetObj);
          showStatus("Widget hinzugefügt.");
        }

        resetWidgetEditor();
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
        applyChartDashboardRolePermissions();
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
        syncWidgetTypeFields();
        await loadDashAvailableTags();
        renderDraftWidgets();
        await loadDashboards();
        applyAdminRolePermissions();
        applyChartDashboardRolePermissions();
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
    with_live_notification_listener(r##"<!-- html --><!doctype html>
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
    .lamp-wrap {
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 0.55rem;
      padding: 0.4rem 0;
    }
    .lamp-circle {
      width: 64px;
      height: 64px;
      border-radius: 999px;
      border: 3px solid #475569;
      background: #1e293b;
      transition: background-color 150ms ease, box-shadow 150ms ease, border-color 150ms ease;
    }
    .lamp-circle.on-ok {
      background: #22c55e;
      border-color: #86efac;
      box-shadow: 0 0 18px rgba(34, 197, 94, 0.55);
    }
    .lamp-circle.on-alarm {
      background: #ef4444;
      border-color: #fca5a5;
      box-shadow: 0 0 18px rgba(239, 68, 68, 0.55);
    }
    .lamp-state-text {
      font-family: monospace;
      font-size: 1rem;
      font-weight: 700;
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
    let tagUnits = {};

    function resolveWidgetUnit(w) {
      const tagUnit = w && w.tag_id != null ? tagUnits[w.tag_id] : "";
      if (tagUnit) return tagUnit;
      return w && typeof w.unit === "string" ? w.unit.trim() : "";
    }

    async function loadTagUnits() {
      const plcResp = await fetch("/api/plcs", { credentials: "same-origin" });
      if (!plcResp.ok) return;
      const plcs = await plcResp.json();
      const map = {};
      for (const plc of plcs) {
        const tResp = await fetch(`/api/plcs/${plc.id}/tags`, { credentials: "same-origin" });
        if (!tResp.ok) continue;
        const tags = await tResp.json();
        for (const t of tags) {
          map[t.id] = typeof t.unit === "string" ? t.unit.trim() : "";
        }
      }
      tagUnits = map;
    }

    function valueToRatio(v, min, max) {
      const span = Math.max(0.0001, max - min);
      return Math.min(1, Math.max(0, (v - min) / span));
    }

    function ratioToPoint(ratio, cx, cy, r) {
      const angle = -135 + ratio * 270;
      const rad = (angle - 90) * Math.PI / 180;
      return {
        x: cx + r * Math.cos(rad),
        y: cy + r * Math.sin(rad),
      };
    }

    function describeArc(cx, cy, r, rStart, rEnd) {
      const a = Math.min(1, Math.max(0, rStart));
      const b = Math.min(1, Math.max(0, rEnd));
      if (b <= a) return "";
      const start = ratioToPoint(a, cx, cy, r);
      const end = ratioToPoint(b, cx, cy, r);
      const sweepDeg = (b - a) * 270;
      const largeArc = sweepDeg > 180 ? 1 : 0;
      return `M ${start.x.toFixed(2)} ${start.y.toFixed(2)} A ${r} ${r} 0 ${largeArc} 1 ${end.x.toFixed(2)} ${end.y.toFixed(2)}`;
    }

    function resolveLimitValue(fixedVal, limitTagId) {
      if (limitTagId) {
        const entry = latestMap[limitTagId];
        return entry && Number.isFinite(Number(entry.value)) ? Number(entry.value) : null;
      }
      return (fixedVal !== null && fixedVal !== undefined && Number.isFinite(Number(fixedVal)))
        ? Number(fixedVal)
        : null;
    }

    function gaugeSvg(value, min, max, unit, low, high) {
      const numVal = Number(value);
      const ratio = valueToRatio(numVal, min, max);
      const cx = 100, cy = 92, r = 64;
      const needle = ratioToPoint(ratio, cx, cy, r);

      const lowRatio = low !== null ? valueToRatio(low, min, max) : 0;
      const highRatio = high !== null ? valueToRatio(high, min, max) : 1;

      const baseArc = describeArc(cx, cy, r, 0, 1);
      const lowAlarmArc = lowRatio > 0 ? describeArc(cx, cy, r, 0, lowRatio) : "";
      const highAlarmArc = highRatio < 1 ? describeArc(cx, cy, r, highRatio, 1) : "";

      const isAlarm =
        (low !== null && numVal < low) ||
        (high !== null && numVal > high);

      const needleColor = isAlarm ? "#f87171" : "#38bdf8";
      const valText = Number.isInteger(Number(numVal))
        ? Number(numVal).toFixed(0)
        : Number(numVal).toFixed(2);
      const labelWithUnit = unit ? `${valText} ${unit}` : valText;

      return `
        <svg viewBox="0 0 200 128" width="220" height="140">
          <path d="${baseArc}" fill="none" stroke="#334155" stroke-width="12" stroke-linecap="butt"/>
          ${lowAlarmArc ? `<path d="${lowAlarmArc}" fill="none" stroke="#ef4444" stroke-width="12" stroke-linecap="butt"/>` : ""}
          ${highAlarmArc ? `<path d="${highAlarmArc}" fill="none" stroke="#ef4444" stroke-width="12" stroke-linecap="butt"/>` : ""}
          <line x1="${cx}" y1="${cy}" x2="${needle.x.toFixed(1)}" y2="${needle.y.toFixed(1)}" stroke="${needleColor}" stroke-width="4" stroke-linecap="round"/>
          <circle cx="${cx}" cy="${cy}" r="6" fill="#f1f5f9"/>
          <text x="${cx}" y="122" text-anchor="middle" fill="${needleColor}" font-family="monospace" font-size="13" font-weight="700">${escapeHtml(labelWithUnit)}</text>
        </svg>
      `;
    }

    function isTruthyBoolValue(entry) {
      if (!entry || entry.value === null || entry.value === undefined) return false;
      if (typeof entry.value === "boolean") return entry.value;
      if (typeof entry.value === "number") return entry.value !== 0;
      const s = String(entry.value).trim().toLowerCase();
      return s === "true" || s === "1" || s === "on" || s === "yes";
    }

    function renderWidgets() {
      gridBoard.innerHTML = "";
      for (const w of widgets) {
        const entry = latestMap[w.tag_id];
        const val = entry ? entry.value : 0;
        const unit = resolveWidgetUnit(w);
        const effectiveLow = resolveLimitValue(w.low, w.low_tag_id);
        const effectiveHigh = resolveLimitValue(w.high, w.high_tag_id);
        const card = document.createElement("div");
        card.className = "widget-card";

        let bodyHtml;
        if (w.type === "gauge") {
          bodyHtml = gaugeSvg(val, w.min ?? 0, w.max ?? 100, unit, effectiveLow, effectiveHigh);
        } else if (w.type === "indicator") {
          const rawBool = isTruthyBoolValue(entry);
          const active = w.invert_bool ? !rawBool : rawBool;
          const lampCls = active
            ? (w.invert_bool ? "on-alarm" : "on-ok")
            : "";
          const stateLabel = entry
            ? (rawBool ? (w.true_label || "EIN") : (w.false_label || "AUS"))
            : "-";
          const color = active ? (w.invert_bool ? "#f87171" : "#86efac") : "#94a3b8";
          bodyHtml = `
            <div class="lamp-wrap">
              <div class="lamp-circle ${lampCls}"></div>
              <div class="lamp-state-text" style="color:${color};">${escapeHtml(stateLabel)}${unit ? ` · ${escapeHtml(unit)}` : ""}</div>
            </div>
          `;
        } else {
          const formattedVal = entry ? valueToFixedOrInteger(Number(val), 2) : "-";
          bodyHtml = `<div class="widget-val">${escapeHtml(formattedVal)}${unit ? ` ${escapeHtml(unit)}` : ""}</div>`;
        }

        const timePart = entry ? " · " + new Date(entry.timestamp_ms).toLocaleTimeString() : "";
        const unitPart = unit ? ` · ${escapeHtml(unit)}` : "";

        card.innerHTML = `
          <div class="widget-title">${escapeHtml(w.title || ("Tag #" + w.tag_id))}</div>
          ${bodyHtml}
          <div class="muted">Tag #${w.tag_id}${unitPart}${timePart}</div>
        `;
        gridBoard.appendChild(card);
      }
    }

    function valueToFixedOrInteger(value, decimals) {
      if (Number.isInteger(value)) return value.toFixed(0);
      return value.toFixed(decimals);
    }

    function escapeHtml(str) {
      return String(str ?? "")
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;");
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
      const ids = [...new Set(
        widgets
          .flatMap((w) => [w.tag_id, w.low_tag_id, w.high_tag_id])
          .filter(Boolean)
      )];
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

      await loadTagUnits();
      await sendHeartbeat();
      await pollLiveValues();
      setInterval(sendHeartbeat, 8000);
      setInterval(pollLiveValues, 1000);
    })();
  </script>
</body>
</html>"##.to_string())
}

/// Übersicht und Verlinkung aller konfigurierten Dashboards (`GET /dashboard/`).
pub(crate) async fn dashboards_overview_page() -> Html<String> {
    with_live_notification_listener(r##"<!doctype html>
<html lang="de">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Dashboards – Übersicht</title>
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
        <h1 style="margin:0;">Konfigurierte Dashboards</h1>
        <div class="muted">Auswahl eines Grid-Dashboards</div>
      </div>
      <div style="display:flex; gap:0.5rem;">
        <a class="btn secondary" href="/chart/">Charts</a>
        <a class="btn secondary" href="/admin/dashboards">Admin / Konfiguration</a>
      </div>
    </header>
    <div id="dashboardsGrid" class="grid">
      <div class="muted">Lade Dashboards...</div>
    </div>
  </div>

  <script>
    const dashboardsGrid = document.getElementById("dashboardsGrid");

    (async function init() {
      const resp = await fetch("/api/dashboards", { credentials: "same-origin" });
      if (resp.status === 401) {
        window.location.href = "/admin";
        return;
      }
      if (!resp.ok) {
        dashboardsGrid.innerHTML = `<div class="muted">Dashboards konnten nicht geladen werden (${resp.status}).</div>`;
        return;
      }
      const list = await resp.json();
      dashboardsGrid.innerHTML = "";
      if (!Array.isArray(list) || list.length === 0) {
        dashboardsGrid.innerHTML = `<div class="muted">Noch keine Dashboards konfiguriert.</div>`;
        return;
      }
      for (const d of list) {
        let count = 0;
        try {
          const arr = JSON.parse(d.widgets_json);
          if (Array.isArray(arr)) count = arr.length;
        } catch (_) {}
        const card = document.createElement("div");
        card.className = "card";
        card.innerHTML = `
          <div>
            <h2>${d.title}</h2>
            <div class="muted">Dashboard #${d.id} · ${count} Widget(s)</div>
          </div>
          <div>
            <a class="btn" href="/dashboard/${d.id}">Dashboard öffnen</a>
          </div>
        `;
        dashboardsGrid.appendChild(card);
      }
    })();
  </script>
</body>
</html>"##.to_string())
}
