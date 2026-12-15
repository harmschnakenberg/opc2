use super::{render_admin_page, with_live_notification_listener};
use axum::response::Html;

/// Admin-Seite zur Parametrierung von Sollwert-Seiten (`GET /admin/setpoints`).
pub(crate) async fn setpoints_admin_page() -> Html<String> {
    let main_html: &str = include_str!("../assets/setpoints_admin_page.html");
    let page_script: &str = include_str!("../assets/setpoints_admin_page.js");

    render_admin_page(
        "Sollwert-Konfiguration",
        "setpoints",
        main_html,
        page_script,
    )

    /*
    let main_html = r##"<!-- html -->
        <section class="card">
          <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:0.75rem;">
            <h2 style="margin:0;">Gespeicherte Sollwert-Seiten</h2>
            <button id="refreshViewsBtn" class="secondary small" type="button">Neu laden</button>
          </div>
          <table>
            <thead>
              <tr>
                <th>ID</th>
                <th>Titel</th>
                <th>Ansicht</th>
                <th>Aktionen</th>
              </tr>
            </thead>
            <tbody id="viewsBody"></tbody>
          </table>
        </section>

        <section id="setpointEditorSection" class="card">
          <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:0.75rem;">
            <h2 id="viewFormTitle" style="margin:0;">Neue Sollwert-Seite anlegen</h2>
            <button id="cancelEditViewBtn" class="secondary small hidden" type="button">Abbrechen</button>
          </div>
          <form id="setpointViewForm">
            <input id="editViewId" type="hidden" />
            <div>
              <label for="viewTitle">Seitentitel</label>
              <input id="viewTitle" required placeholder="z. B. Kältekreis 1 Sollwerte" />
            </div>

            <h2 style="margin-top:0.75rem;">Zeile hinzufügen</h2>
            <div class="grid-3">
              <div>
                <label for="spTagSelect">Soll-Tag (nur schreibbare Tags)</label>
                <select id="spTagSelect"></select>
              </div>
              <div>
                <label for="actTagSelect">Ist-Tag (Anzeige)</label>
                <select id="actTagSelect"></select>
              </div>
              <div>
                <label for="rowDesc">Beschreibung (vorbelegt mit Soll-Tag, änderbar)</label>
                <input id="rowDesc" placeholder="z. B. Vorlauftemperatur Soll" />
              </div>
              <div>
                <label for="rowMin">Minimum</label>
                <input id="rowMin" type="number" step="any" value="0" required />
              </div>
              <div>
                <label for="rowMax">Maximum</label>
                <input id="rowMax" type="number" step="any" value="100" required />
              </div>
            </div>

            <button id="addRowBtn" class="secondary small" type="button" style="margin-bottom:0.9rem;">+ Zeile zur Liste hinzufügen</button>

            <table>
              <thead>
                <tr>
                  <th>Beschreibung</th>
                  <th>Ist-Tag</th>
                  <th>Soll-Tag (Rolle)</th>
                  <th>Min</th>
                  <th>Max</th>
                  <th>Aktionen</th>
                </tr>
              </thead>
              <tbody id="draftRowsBody"></tbody>
            </table>

            <div style="margin-top:1rem;">
              <button type="submit">Sollwert-Seite speichern</button>
            </div>
          </form>
        </section>
      "##;
    */
    /*
        let page_script = r##"//js
          const viewsBody = document.getElementById("viewsBody");
          const setpointEditorSection = document.getElementById("setpointEditorSection");
          const setpointViewForm = document.getElementById("setpointViewForm");
          const editViewId = document.getElementById("editViewId");
          const viewFormTitle = document.getElementById("viewFormTitle");
          const cancelEditViewBtn = document.getElementById("cancelEditViewBtn");
          const spTagSelect = document.getElementById("spTagSelect");
          const actTagSelect = document.getElementById("actTagSelect");
          const rowDescInput = document.getElementById("rowDesc");
          const draftRowsBody = document.getElementById("draftRowsBody");

          let allTags = [];
          let writableTags = [];
          let tagById = {};
          let draftItems = [];
          let descriptionTouchedManually = false;

          function applySetpointAdminPermissions() {
            const isAdmin = window.currentUserRole === "admin";
            setpointEditorSection.classList.toggle("hidden", !isAdmin);
            document.querySelectorAll("button[data-edit], button[data-del]").forEach((btn) => {
              btn.classList.toggle("hidden", !isAdmin);
            });
          }

          async function loadAllTags() {
            const plcResp = await apiFetch("/api/plcs");
            if (!plcResp.ok) return;
            const plcs = await plcResp.json();
            const plcMap = {};
            for (const p of plcs) plcMap[p.id] = p.name;

            const collected = [];
            const map = {};
            for (const plc of plcs) {
              const tResp = await apiFetch(`/api/plcs/${plc.id}/tags`);
              if (!tResp.ok) continue;
              const tags = await tResp.json();
              for (const t of tags) {
                const enriched = { ...t, plcName: plcMap[t.plc_id] || "" };
                collected.push(enriched);
                map[t.id] = enriched;
              }
            }

            allTags = collected;
            writableTags = collected.filter((t) => Boolean(t.writable));
            tagById = map;

            spTagSelect.innerHTML = "";
            for (const t of writableTags) {
              const opt = document.createElement("option");
              opt.value = String(t.id);
              const roleLbl = (t.min_write_role || "operator").toLowerCase();
              opt.textContent = `${t.name} (${t.plcName}, Rolle: ${roleLbl})`;
              spTagSelect.appendChild(opt);
            }

            actTagSelect.innerHTML = "";
            for (const t of allTags) {
              const opt = document.createElement("option");
              opt.value = String(t.id);
              opt.textContent = `${t.name} (${t.plcName})`;
              actTagSelect.appendChild(opt);
            }

            syncDefaultDescriptionFromSetpointTag(true);
          }

          function syncDefaultDescriptionFromSetpointTag(forceIfEmpty = false) {
            const spId = parseInt(spTagSelect.value, 10);
            const spTag = tagById[spId];
            if (!spTag) return;
            if (!descriptionTouchedManually || (forceIfEmpty && !rowDescInput.value.trim())) {
              rowDescInput.value = spTag.name;
            }
          }

          rowDescInput.addEventListener("input", () => {
            descriptionTouchedManually = rowDescInput.value.trim().length > 0;
          });

          spTagSelect.addEventListener("change", () => {
            syncDefaultDescriptionFromSetpointTag(false);
          });

          function renderDraftItems() {
            draftRowsBody.innerHTML = "";
            if (draftItems.length === 0) {
              draftRowsBody.innerHTML = `<tr><td colspan="6" class="muted">Noch keine Zeilen hinzugefügt.</td></tr>`;
              return;
            }

            draftItems.forEach((item, idx) => {
              const actTag = tagById[item.actual_tag_id];
              const spTag = tagById[item.setpoint_tag_id];
              const roleLbl = spTag ? (spTag.min_write_role || "operator").toLowerCase() : "operator";
              const tr = document.createElement("tr");
              tr.innerHTML = `
                <td>${escapeHtml(item.description)}</td>
                <td>${escapeHtml(actTag ? actTag.name : ("Tag #" + item.actual_tag_id))}</td>
                <td>${escapeHtml(spTag ? spTag.name : ("Tag #" + item.setpoint_tag_id))} <code>${escapeHtml(roleLbl)}</code></td>
                <td>${item.min_val}</td>
                <td>${item.max_val}</td>
                <td><button class="danger" type="button" data-rm="${idx}">Entfernen</button></td>
              `;
              tr.querySelector("button[data-rm]").addEventListener("click", () => {
                draftItems.splice(idx, 1);
                renderDraftItems();
              });
              draftRowsBody.appendChild(tr);
            });
          }

          document.getElementById("addRowBtn").addEventListener("click", () => {
            clearStatus();
            const spTagId = parseInt(spTagSelect.value, 10);
            const actTagId = parseInt(actTagSelect.value, 10);
            const minVal = parseFloat(document.getElementById("rowMin").value);
            const maxVal = parseFloat(document.getElementById("rowMax").value);

            if (!Number.isFinite(spTagId) || !Number.isFinite(actTagId)) {
              showStatus("Bitte Soll-Tag und Ist-Tag auswählen (Soll-Tag muss schreibbar sein).", true);
              return;
            }
            if (!Number.isFinite(minVal) || !Number.isFinite(maxVal) || maxVal < minVal) {
              showStatus("Ungültiger Bereich: Maximum muss größer oder gleich Minimum sein.", true);
              return;
            }

            const spTag = tagById[spTagId];
            const desc = rowDescInput.value.trim() || (spTag ? spTag.name : `Sollwert #${spTagId}`);

            draftItems.push({
              description: desc,
              actual_tag_id: actTagId,
              setpoint_tag_id: spTagId,
              min_val: minVal,
              max_val: maxVal,
              sort_order: draftItems.length,
            });

            rowDescInput.value = "";
            descriptionTouchedManually = false;
            syncDefaultDescriptionFromSetpointTag(true);
            renderDraftItems();
          });

          function resetViewForm() {
            setpointViewForm.reset();
            editViewId.value = "";
            draftItems = [];
            descriptionTouchedManually = false;
            viewFormTitle.textContent = "Neue Sollwert-Seite anlegen";
            cancelEditViewBtn.classList.add("hidden");
            syncDefaultDescriptionFromSetpointTag(true);
            renderDraftItems();
          }

          async function startEditView(view) {
            const resp = await apiFetch(`/api/setpoints/${view.id}`);
            if (!resp.ok) {
              showStatus("Details konnten nicht geladen werden.", true);
              return;
            }
            const detail = await resp.json();
            editViewId.value = String(detail.id);
            document.getElementById("viewTitle").value = detail.title;
            draftItems = (detail.items || []).map((it, i) => ({
              description: it.description,
              actual_tag_id: it.actual_tag_id,
              setpoint_tag_id: it.setpoint_tag_id,
              min_val: it.min_val,
              max_val: it.max_val,
              sort_order: i,
            }));
            viewFormTitle.textContent = `Sollwert-Seite #${detail.id} bearbeiten`;
            cancelEditViewBtn.classList.remove("hidden");
            renderDraftItems();
          }

          async function deleteView(view) {
            if (!confirm(`Sollwert-Seite '${view.title}' (ID ${view.id}) löschen?`)) return;
            const resp = await apiFetch(`/api/setpoints/${view.id}`, { method: "DELETE" });
            if (resp.status === 204) {
              showStatus(`Sollwert-Seite '${view.title}' gelöscht.`);
              if (editViewId.value === String(view.id)) resetViewForm();
              await loadViews();
            } else {
              showStatus((await resp.text()) || "Löschen fehlgeschlagen.", true);
            }
          }

          async function loadViews() {
            const resp = await apiFetch("/api/setpoints");
            if (!resp.ok) {
              showStatus("Sollwert-Seiten konnten nicht geladen werden (" + resp.status + ").", true);
              return;
            }
            const list = await resp.json();
            viewsBody.innerHTML = "";
            if (!Array.isArray(list) || list.length === 0) {
              viewsBody.innerHTML = `<tr><td colspan="4" class="muted">Noch keine Sollwert-Seiten angelegt.</td></tr>`;
              return;
            }

            for (const v of list) {
              const tr = document.createElement("tr");
              tr.innerHTML = `
                <td>${v.id}</td>
                <td>${escapeHtml(v.title)}</td>
                <td><a href="/setpoint/${v.id}"><code>/setpoint/${v.id}</code></a></td>
                <td class="actions">
                  <button class="secondary small" type="button" data-edit="${v.id}">Bearbeiten</button>
                  <button class="danger" type="button" data-del="${v.id}">Löschen</button>
                </td>
              `;
              tr.querySelector("button[data-edit]").addEventListener("click", () => startEditView(v));
              tr.querySelector("button[data-del]").addEventListener("click", () => deleteView(v));
              viewsBody.appendChild(tr);
            }
            applySetpointAdminPermissions();
          }

          setpointViewForm.addEventListener("submit", async (e) => {
            e.preventDefault();
            clearStatus();
            const payload = {
              title: document.getElementById("viewTitle").value.trim(),
              items: draftItems.map((it, i) => ({ ...it, sort_order: i })),
            };
            const id = editViewId.value;
            const resp = id
              ? await apiFetch(`/api/setpoints/${id}`, { method: "PUT", body: JSON.stringify(payload) })
              : await apiFetch("/api/setpoints", { method: "POST", body: JSON.stringify(payload) });

            if (resp.ok) {
              showStatus("Sollwert-Seite gespeichert.");
              resetViewForm();
              await loadViews();
            } else {
              showStatus((await resp.text()) || "Speichern fehlgeschlagen.", true);
            }
          });

          document.getElementById("refreshViewsBtn").addEventListener("click", loadViews);
          cancelEditViewBtn.addEventListener("click", resetViewForm);

          async function onAuthenticated() {
            await loadAllTags();
            renderDraftItems();
            await loadViews();
            applySetpointAdminPermissions();
          }
        "##;
    */
}

/// Sollwert-Ansicht (`/setpoint/:setpoint_id`) mit Beschreibung, Ist-Wert und editierbarem Sollwert.
pub(crate) async fn setpoint_view_page() -> Html<String> {
    let html: &str = include_str!("../assets/setpoint_view_page.html");
    with_live_notification_listener(html.to_string())
    /*
        let html = r##"<!-- html --><!doctype html>
    <html lang="de">
    <head>
      <meta charset="utf-8" />
      <meta name="viewport" content="width=device-width, initial-scale=1" />
      <title>Sollwerte – Ansicht</title>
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
          --ok: #22c55e;
          --danger: #ef4444;
        }
        * { box-sizing: border-box; }
        body {
          margin: 0;
          font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif;
          background: var(--bg);
          color: var(--text);
        }
        .wrap { max-width: 1180px; margin: 1.5rem auto 3rem; padding: 0 1rem; }
        header {
          display: flex;
          justify-content: space-between;
          align-items: center;
          flex-wrap: wrap;
          gap: 1rem;
          margin-bottom: 1.25rem;
        }
        .card {
          background: var(--panel);
          border: 1px solid var(--border);
          border-radius: 10px;
          padding: 1rem;
          margin-bottom: 1rem;
        }
        a.btn, button {
          background: #334155;
          color: var(--text);
          text-decoration: none;
          border: 0;
          padding: 0.45rem 0.8rem;
          border-radius: 6px;
          font-weight: 600;
          font-size: 0.9rem;
          cursor: pointer;
        }
        button.primary { background: var(--accent); color: var(--accent-text); }
        button:disabled { opacity: 0.45; cursor: not-allowed; }
        .sp-grid {
          width: 100%;
          border-collapse: collapse;
        }
        .sp-grid th, .sp-grid td {
          padding: 0.7rem 0.65rem;
          border-bottom: 1px solid var(--border);
          text-align: left;
          vertical-align: middle;
        }
        .sp-grid th { color: var(--muted); font-size: 0.85rem; }
        .actual-box {
          display: inline-flex;
          align-items: baseline;
          gap: 0.35rem;
          background: #0b1220;
          color: #f8fafc;
          border: 1px solid var(--border);
          border-radius: 6px;
          padding: 0.45rem 0.7rem;
          font-family: monospace;
          font-size: 1rem;
          font-weight: 700;
          min-width: 120px;
        }
        .setpoint-box {
          display: inline-flex;
          align-items: center;
          gap: 0.45rem;
          background: #f8fafc;
          color: #0f172a;
          border: 1px solid #cbd5e1;
          border-radius: 6px;
          padding: 0.25rem 0.6rem;
        }
        .setpoint-box.locked {
          background: #cbd5e1;
          opacity: 0.75;
        }
        .setpoint-box input {
          width: 110px;
          border: 0;
          background: transparent;
          color: #0f172a;
          font-family: monospace;
          font-size: 1rem;
          font-weight: 700;
          padding: 0.2rem;
          outline: none;
        }
        .setpoint-unit {
          color: #0f172a;
          font-family: monospace;
          font-size: 0.92rem;
          font-weight: 600;
          user-select: none;
        }
        .muted { color: var(--muted); font-size: 0.84rem; }
        .msg {
          padding: 0.65rem 0.9rem;
          border-radius: 8px;
          margin-bottom: 1rem;
          display: none;
          font-size: 0.9rem;
        }
        .msg.ok { display: block; background: rgba(34, 197, 94, 0.15); border: 1px solid var(--ok); color: #86efac; }
        .msg.err { display: block; background: rgba(239, 68, 68, 0.15); border: 1px solid var(--danger); color: #fca5a5; }

        .tooltip {
          position: relative;
          display: inline-block;
          cursor: pointer;
        }

        .tooltip .tooltiptext {
          visibility: hidden;
          width: 120px;
          background-color: #555;
          color: #fff;
          text-align: center;
          padding: 5px 0;
          border-radius: 6px;
          position: absolute;
          z-index: 1;
          bottom: 125%;
          left: 50%;
          margin-left: -60px;
          opacity: 0;
          transition: opacity 0.3s;
        }

        .tooltip:hover .tooltiptext {
          visibility: visible;
          opacity: 1;
        }
      </style>
    </head>
    <body>
      <div class="wrap">
        <header>
          <div>
            <h1 id="spTitle" style="margin:0;">Sollwerte werden geladen...</h1>
            <div id="spSub" class="muted"></div>
          </div>
          <div style="display:flex; gap:0.5rem;">
            <a class="btn" href="/setpoint">Alle Sollwert-Seiten</a>
            <a class="btn" href="/admin/setpoints">Konfiguration</a>
          </div>
        </header>

        <div id="msgBox" class="msg"></div>

        <div class="card">
          <table class="sp-grid">
            <thead>
              <tr>
                <th>Beschreibung</th>
                <th>Ist</th>
                <th>Soll</th>
                <th>Bereich / Rolle</th>
                <th>Aktion</th>
              </tr>
            </thead>
            <tbody id="spBody"></tbody>
          </table>
        </div>
      </div>

      <script>
        const setpointId = parseInt(window.location.pathname.split("/").filter(Boolean).pop(), 10);
        const spBody = document.getElementById("spBody");
        const msgBox = document.getElementById("msgBox");

        let items = [];
        let liveMap = {};
        let draftValues = {};
        let dirtyInputs = {};

        function showMsg(text, isErr = false) {
          msgBox.textContent = text;
          msgBox.className = "msg " + (isErr ? "err" : "ok");
        }

        function escapeHtml(s) {
          return String(s ?? "")
            .replaceAll("&", "&amp;")
            .replaceAll("<", "&lt;")
            .replaceAll(">", "&gt;")
            .replaceAll('"', "&quot;");
        }

        function fmtNum(v) {
          if (v === null || v === undefined || !Number.isFinite(Number(v))) return "-";
          const n = Number(v);
          return Number.isInteger(n) ? n.toFixed(0) : n.toFixed(2);
        }

        function getInitialSetpointValue(item) {
          const spEntry = liveMap[item.setpoint_tag_id];
          if (spEntry && Number.isFinite(Number(spEntry.value))) {
            return String(Number(spEntry.value));
          }
          return String(item.min_val);
        }

        function buildRowsOnce() {
          spBody.innerHTML = "";
          if (!Array.isArray(items) || items.length === 0) {
            spBody.innerHTML = `<tr><td colspan="5" class="muted">Keine Sollwert-Zeilen konfiguriert.</td></tr>`;
            return;
          }

          for (const item of items) {
            if (draftValues[item.id] === undefined) {
              draftValues[item.id] = getInitialSetpointValue(item);
            }

            const spUnit = item.setpoint_unit || "";
            const canWrite = Boolean(item.can_write);

            const tr = document.createElement("tr");
            tr.setAttribute("data-row-id", String(item.id));
            tr.innerHTML = `
              <td>
                <strong>${escapeHtml(item.description)}</strong>
                <div class="muted">${escapeHtml(item.setpoint_tag_name)}</div>
              </td>
              <td>
                <div class="actual-box">
                  <span data-act-val="${item.id}">-</span>
                  ${item.actual_unit ? `<span class="muted">${escapeHtml(item.actual_unit)}</span>` : ""}
                </div>
              </td>
              <td>
                <div class="tooltip setpoint-box ${canWrite ? "" : "locked"}">
                  <input type="number" step="any" data-inp="${item.id}" value="${escapeHtml(draftValues[item.id])}" ${canWrite ? "" : "disabled"} />
                  ${spUnit ? `<span class="setpoint-unit">${escapeHtml(spUnit)}</span>` : ""}
                  <span class="tooltiptext">
                    <div>${item.min_val} .. ${item.max_val}</div>
                    <div class="muted">Mindestrolle: <code>${escapeHtml(item.min_write_role)}</code></div>
                  </span>
                </div>
              </td>
              <td>
                <div>${item.min_val} .. ${item.max_val}</div>
                <div class="muted">Mindestrolle: <code>${escapeHtml(item.min_write_role)}</code></div>
              </td>
              <td>
                <button class="primary" type="button" data-send="${item.id}" ${canWrite ? "" : "disabled"}>Senden</button>
              </td>
            `;

            const inp = tr.querySelector(`input[data-inp="${item.id}"]`);
            inp.addEventListener("input", () => {
              draftValues[item.id] = inp.value;
              dirtyInputs[item.id] = true;
            });
            inp.addEventListener("blur", () => {
              if (inp.value.trim() === "") {
                dirtyInputs[item.id] = false;
                draftValues[item.id] = getInitialSetpointValue(item);
                inp.value = draftValues[item.id];
              }
            });
            inp.addEventListener("keydown", (e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                sendSetpoint(item, inp);
              }
            });

            const sendBtn = tr.querySelector(`button[data-send="${item.id}"]`);
            sendBtn.addEventListener("click", () => sendSetpoint(item, inp));

            spBody.appendChild(tr);
          }

          updateLiveValuesInPlace();
        }

        function updateLiveValuesInPlace() {
          if (!Array.isArray(items)) return;

          for (const item of items) {
            const actEntry = liveMap[item.actual_tag_id];
            const actEl = spBody.querySelector(`[data-act-val="${item.id}"]`);
            if (actEl) {
              actEl.textContent = actEntry ? fmtNum(actEntry.value) : "-";
            }

            const inp = spBody.querySelector(`input[data-inp="${item.id}"]`);
            if (inp) {
              const isFocused = document.activeElement === inp;
              const isDirty = Boolean(dirtyInputs[item.id]);
              if (!isFocused && !isDirty) {
                const nextVal = getInitialSetpointValue(item);
                draftValues[item.id] = nextVal;
                if (inp.value !== nextVal) {
                  inp.value = nextVal;
                }
              }
            }
          }
        }

        async function sendSetpoint(item, inp) {
          const val = parseFloat(inp.value);
          if (!Number.isFinite(val)) {
            showMsg("Bitte einen gültigen Zahlenwert eingeben.", true);
            return;
          }
          if (val < item.min_val || val > item.max_val) {
            showMsg(
              `Wert ${val} liegt außerhalb des erlaubten Bereichs [${item.min_val} .. ${item.max_val}] für '${item.description}'.`,
              true
            );
            return;
          }

          const resp = await fetch(`/api/setpoints/items/${item.id}/write`, {
            method: "POST",
            credentials: "same-origin",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ value: val }),
          });

          if (resp.ok) {
            draftValues[item.id] = String(val);
            dirtyInputs[item.id] = false;
            showMsg(`Sollwert ${val} für '${item.description}' gesendet.`);
          } else {
            showMsg((await resp.text()) || `Schreiben fehlgeschlagen (${resp.status}).`, true);
          }
        }

        async function pollLive() {
          const ids = [...new Set(items.flatMap((i) => [i.actual_tag_id, i.setpoint_tag_id]).filter(Boolean))];
          if (ids.length === 0) return;
          const resp = await fetch(`/api/live-values?tag_ids=${encodeURIComponent(ids.join(","))}`, {
            credentials: "same-origin",
          });
          if (resp.ok) {
            const list = await resp.json();
            for (const entry of list) {
              liveMap[entry.tag_id] = entry;
            }
            updateLiveValuesInPlace();
          }
        }

        (async function init() {
          const resp = await fetch(`/api/setpoints/${setpointId}`, { credentials: "same-origin" });
          if (resp.status === 401) {
            window.location.href = "/admin";
            return;
          }
          if (!resp.ok) {
            document.getElementById("spTitle").textContent = "Sollwert-Seite nicht gefunden";
            return;
          }
          const data = await resp.json();
          document.getElementById("spTitle").textContent = data.title;
          document.title = data.title + " – Sollwerte";
          document.getElementById("spSub").textContent = `Setpoint-Seite #${data.id}`;
          items = data.items || [];
          buildRowsOnce();
          await pollLive();
          setInterval(pollLive, 1000);
        })();
      </script>
    </body>
    </html>"##.to_string();
    */
}

/// Übersicht aller konfigurierten Sollwert-Seiten (`GET /setpoint`).
pub(crate) async fn setpoints_overview_page() -> Html<String> {
    let html: &str = include_str!("../assets/setpoints_overview_page.html");
    with_live_notification_listener(html.to_string())
    /*
        with_live_notification_listener(r##"<!-- html --><!doctype html>
    <html lang="de">
    <head>
      <meta charset="utf-8" />
      <meta name="viewport" content="width=device-width, initial-scale=1" />
      <title>Sollwerte – Übersicht</title>
      <style>
        :root {
          --bg: #0f172a;
          --panel: #1e293b;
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
            <h1 style="margin:0;">Konfigurierte Sollwert-Seiten</h1>
            <div class="muted">Auswahl einer Sollwert-Ansicht</div>
          </div>
          <div style="display:flex; gap:0.5rem;">
            <a class="btn secondary" href="/dashboard">Dashboards</a>
            <a class="btn secondary" href="/chart">Charts</a>
            <a class="btn secondary" href="/admin/setpoints">Admin / Konfiguration</a>
          </div>
        </header>
        <div id="spGrid" class="grid">
          <div class="muted">Lade Sollwert-Seiten...</div>
        </div>
      </div>

      <script>
        const spGrid = document.getElementById("spGrid");

        (async function init() {
          const resp = await fetch("/api/setpoints", { credentials: "same-origin" });
          if (resp.status === 401) {
            window.location.href = "/admin";
            return;
          }
          if (!resp.ok) {
            spGrid.innerHTML = `<div class="muted">Sollwert-Seiten konnten nicht geladen werden (${resp.status}).</div>`;
            return;
          }
          const list = await resp.json();
          spGrid.innerHTML = "";
          if (!Array.isArray(list) || list.length === 0) {
            spGrid.innerHTML = `<div class="muted">Noch keine Sollwert-Seiten konfiguriert.</div>`;
            return;
          }
          for (const v of list) {
            const card = document.createElement("div");
            card.className = "card";
            card.innerHTML = `
              <div>
                <h2>${v.title}</h2>
                <div class="muted">Setpoint-Seite #${v.id}</div>
              </div>
              <div>
                <a class="btn" href="/setpoint/${v.id}">Sollwerte öffnen</a>
              </div>
            `;
            spGrid.appendChild(card);
          }
        })();
      </script>
    </body>
    </html>"##.to_string())

    */
}
