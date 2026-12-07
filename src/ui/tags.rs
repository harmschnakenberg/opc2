use super::render_admin_page;
use axum::response::Html;

/// Liefert die HTML-Seite zur Verwaltung der OPC-UA-Tags inkl. Adressraum-Browser (`GET /admin/tags`).
pub(crate) async fn tags_admin_page() -> Html<String> {
    let main_html = r##"
      <section class="card">
        <div style="display:flex; justify-content:space-between; align-items:end; flex-wrap:wrap; gap:1rem; margin-bottom:1rem;">
          <div style="min-width:260px; flex:1; max-width:420px;">
            <label for="plcSelect">Zugehörige SPS auswählen</label>
            <select id="plcSelect" style="margin-bottom:0;"></select>
          </div>
          <button id="refreshTagsBtn" class="secondary small" type="button">Tags neu laden</button>
        </div>

        <table>
          <thead>
            <tr>
              <th>ID</th>
              <th>Name</th>
              <th>Node-ID</th>
              <th>Datentyp</th>
              <th>Deadband</th>
              <th>Intervall (ms)</th>
              <th>Logging</th>
              <th>Aktionen</th>
            </tr>
          </thead>
          <tbody id="tagsBody"></tbody>
        </table>
      </section>

      <section class="card">
        <div style="display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:0.75rem; margin-bottom:0.75rem;">
          <div>
            <h2 style="margin:0;">OPC-UA Adressraum durchsuchen (Browse)</h2>
            <div id="browseBreadcrumb" class="muted" style="margin-top:0.25rem;">Pfad: Objects (i=85)</div>
          </div>
          <div class="actions">
            <button id="browseRootBtn" class="secondary small" type="button">Root (Objects)</button>
            <button id="browseUpBtn" class="secondary small" type="button">Eine Ebene hoch</button>
            <button id="browseRefreshBtn" class="small" type="button">Knoten laden</button>
          </div>
        </div>

        <div id="browseTreeBox" style="max-height:280px; overflow-y:auto; border:1px solid var(--border); border-radius:8px; padding:0.5rem; background:var(--panel-2);">
          <div class="muted">Wähle eine SPS und klicke auf „Knoten laden“, um den Adressraum zu durchsuchen.</div>
        </div>
      </section>

      <section class="card">
        <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:0.75rem;">
          <h2 id="tagFormTitle" style="margin:0;">Neuen Tag anlegen</h2>
          <button id="cancelEditTagBtn" class="secondary small hidden" type="button">Bearbeitung abbrechen</button>
        </div>
        <form id="tagForm">
          <input id="editTagId" type="hidden" />
          <div class="grid-3">
            <div>
              <label for="tagName">Tag-Name</label>
              <input id="tagName" required placeholder="z. B. Temperatur Kessel 1" />
            </div>
            <div>
              <label for="tagNodeId">OPC-UA Node-ID</label>
              <input id="tagNodeId" required placeholder='ns=3;s="DB1"."Temp"' />
            </div>
            <div>
              <label for="tagDataType">Datentyp</label>
              <select id="tagDataType">
                <option value="real" selected>real (Gleitkomma)</option>
                <option value="int">int (Ganzzahl)</option>
                <option value="bool">bool (Digital)</option>
              </select>
            </div>
            <div>
              <label for="tagDeadband">Deadband (&ge; 0)</label>
              <input id="tagDeadband" type="number" step="any" min="0" value="0.1" required />
            </div>
            <div>
              <label for="tagInterval">Abtastintervall (ms, min. 10)</label>
              <input id="tagInterval" type="number" step="1" min="10" value="1000" required />
            </div>
            <div style="display:flex; align-items:center; gap:0.5rem; padding-top:1.2rem;">
              <input id="tagLogEnabled" type="checkbox" checked style="width:auto; margin:0;" />
              <label for="tagLogEnabled" style="margin:0; color:var(--text);">In Datenbank loggen</label>
            </div>
          </div>
          <button id="tagSubmitBtn" type="submit">Tag anlegen</button>
        </form>
      </section>
    "##;

    let page_script = r##"
      const plcSelect = document.getElementById("plcSelect");
      const tagsBody = document.getElementById("tagsBody");
      const tagForm = document.getElementById("tagForm");
      const editTagId = document.getElementById("editTagId");
      const tagFormTitle = document.getElementById("tagFormTitle");
      const tagSubmitBtn = document.getElementById("tagSubmitBtn");
      const cancelEditTagBtn = document.getElementById("cancelEditTagBtn");
      const browseTreeBox = document.getElementById("browseTreeBox");
      const browseBreadcrumb = document.getElementById("browseBreadcrumb");

      let browseStack = [{ nodeId: "i=85", label: "Objects (i=85)" }];

      function updateBreadcrumb() {
        browseBreadcrumb.textContent = "Pfad: " + browseStack.map((s) => s.label).join(" / ");
      }

      function resetBrowseStack() {
        browseStack = [{ nodeId: "i=85", label: "Objects (i=85)" }];
        updateBreadcrumb();
      }

      async function browseNode(nodeId, label = null) {
        const plcId = plcSelect.value;
        if (!plcId) {
          showStatus("Bitte zuerst eine SPS auswählen.", true);
          return;
        }
        clearStatus();
        browseTreeBox.innerHTML = `<div class="muted">Lade OPC-UA Knoten für <code>${escapeHtml(nodeId)}</code>...</div>`;

        const resp = await apiFetch(`/api/plcs/${plcId}/browse?node_id=${encodeURIComponent(nodeId)}`);
        if (!resp.ok) {
          const msg = (await resp.text()) || `Browse fehlgeschlagen (${resp.status}).`;
          browseTreeBox.innerHTML = `<div class="muted">${escapeHtml(msg)}</div>`;
          showStatus(msg, true);
          return;
        }

        if (label) {
          const existingIdx = browseStack.findIndex((s) => s.nodeId === nodeId);
          if (existingIdx >= 0) {
            browseStack = browseStack.slice(0, existingIdx + 1);
          } else {
            browseStack.push({ nodeId, label });
          }
        }
        updateBreadcrumb();

        const nodes = await resp.json();
        browseTreeBox.innerHTML = "";
        if (!Array.isArray(nodes) || nodes.length === 0) {
          browseTreeBox.innerHTML = `<div class="muted">Keine untergeordneten Knoten gefunden.</div>`;
          return;
        }

        for (const n of nodes) {
          const row = document.createElement("div");
          row.style.cssText = "display:flex; justify-content:space-between; align-items:center; gap:0.75rem; padding:0.45rem 0.5rem; border-bottom:1px solid var(--border);";

          const left = document.createElement("div");
          const kindBadge = n.is_variable ? "VAR" : escapeHtml(n.node_class);
          left.innerHTML = `
            <code>${kindBadge}</code>
            <strong>${escapeHtml(n.display_name)}</strong>
            <span class="muted">(${escapeHtml(n.browse_name)})</span>
            <div class="muted"><code>${escapeHtml(n.node_id)}</code></div>
          `;

          const right = document.createElement("div");
          right.className = "actions";

          const openBtn = document.createElement("button");
          openBtn.type = "button";
          openBtn.className = "secondary small";
          openBtn.textContent = "Öffnen";
          openBtn.addEventListener("click", () => browseNode(n.node_id, n.display_name));
          right.appendChild(openBtn);

          if (n.is_variable) {
            const pickBtn = document.createElement("button");
            pickBtn.type = "button";
            pickBtn.className = "small";
            pickBtn.textContent = "Übernehmen";
            pickBtn.addEventListener("click", () => {
              const nameInput = document.getElementById("tagName");
              const nodeInput = document.getElementById("tagNodeId");
              const typeSelect = document.getElementById("tagDataType");
              nodeInput.value = n.node_id;
              if (!nameInput.value.trim()) {
                nameInput.value = n.display_name;
              }
              if (n.suggested_data_type) {
                typeSelect.value = String(n.suggested_data_type).toLowerCase();
              }
              tagForm.scrollIntoView({ behavior: "smooth" });
              showStatus(`Node-ID '${n.node_id}' in das Tag-Formular übernommen.`);
            });
            right.appendChild(pickBtn);
          }

          row.appendChild(left);
          row.appendChild(right);
          browseTreeBox.appendChild(row);
        }
      }

      function resetTagForm() {
        tagForm.reset();
        editTagId.value = "";
        document.getElementById("tagDeadband").value = "0.1";
        document.getElementById("tagInterval").value = "1000";
        document.getElementById("tagLogEnabled").checked = true;
        tagFormTitle.textContent = "Neuen Tag anlegen";
        tagSubmitBtn.textContent = "Tag anlegen";
        cancelEditTagBtn.classList.add("hidden");
      }

      function startEditTag(tag) {
        editTagId.value = tag.id;
        document.getElementById("tagName").value = tag.name;
        document.getElementById("tagNodeId").value = tag.node_id;
        document.getElementById("tagDataType").value = String(tag.data_type).toLowerCase();
        document.getElementById("tagDeadband").value = tag.deadband;
        document.getElementById("tagInterval").value = tag.sampling_interval_ms;
        document.getElementById("tagLogEnabled").checked = tag.log_enabled !== false;
        tagFormTitle.textContent = `Tag #${tag.id} bearbeiten`;
        tagSubmitBtn.textContent = "Änderungen speichern";
        cancelEditTagBtn.classList.remove("hidden");
        tagForm.scrollIntoView({ behavior: "smooth" });
      }

      async function loadPlcDropdown() {
        const resp = await apiFetch("/api/plcs");
        if (!resp.ok) {
          showStatus("SPS-Liste konnte nicht geladen werden (" + resp.status + ").", true);
          return;
        }
        const plcs = await resp.json();
        plcSelect.innerHTML = "";
        if (plcs.length === 0) {
          plcSelect.innerHTML = `<option value="">Keine SPS vorhanden</option>`;
          tagsBody.innerHTML = `<tr><td colspan="8" class="muted">Bitte zuerst unter „SPS-Konfiguration“ eine SPS anlegen.</td></tr>`;
          return;
        }

        const urlPlcId = new URLSearchParams(window.location.search).get("plc_id");
        for (const plc of plcs) {
          const opt = document.createElement("option");
          opt.value = plc.id;
          opt.textContent = `#${plc.id} – ${plc.name} (${plc.endpoint_url})`;
          if (urlPlcId && String(plc.id) === urlPlcId) {
            opt.selected = true;
          }
          plcSelect.appendChild(opt);
        }

        await loadTagsForSelectedPlc();
      }

      async function loadTagsForSelectedPlc() {
        const plcId = plcSelect.value;
        if (!plcId) return;

        const resp = await apiFetch(`/api/plcs/${plcId}/tags`);
        if (!resp.ok) {
          showStatus("Tags konnten nicht geladen werden (" + resp.status + ").", true);
          return;
        }
        const tags = await resp.json();
        tagsBody.innerHTML = "";
        if (tags.length === 0) {
          tagsBody.innerHTML = `<tr><td colspan="8" class="muted">Für diese SPS sind noch keine Tags angelegt.</td></tr>`;
          return;
        }
        for (const tag of tags) {
          const tr = document.createElement("tr");
          const logBadge = tag.log_enabled !== false ? "<code>aktiv</code>" : `<span class="muted">aus</span>`;
          tr.innerHTML = `
            <td>${tag.id}</td>
            <td>${escapeHtml(tag.name)}</td>
            <td><code>${escapeHtml(tag.node_id)}</code></td>
            <td>${escapeHtml(tag.data_type)}</td>
            <td>${tag.deadband}</td>
            <td>${tag.sampling_interval_ms}</td>
            <td>${logBadge}</td>
            <td class="actions">
              <button class="secondary small" data-edit="${tag.id}" type="button">Bearbeiten</button>
              <button class="danger" data-del="${tag.id}" type="button">Löschen</button>
            </td>
          `;
          tr.querySelector("button[data-edit]").addEventListener("click", () => startEditTag(tag));
          tr.querySelector("button[data-del]").addEventListener("click", () => deleteTag(tag));
          tagsBody.appendChild(tr);
        }
      }

      async function deleteTag(tag) {
        if (!confirm(`Tag '${tag.name}' (ID ${tag.id}) wirklich löschen?`)) return;
        clearStatus();
        const resp = await apiFetch(`/api/tags/${tag.id}`, { method: "DELETE" });
        if (resp.status === 204) {
          showStatus(`Tag '${tag.name}' wurde gelöscht.`);
          if (editTagId.value === String(tag.id)) resetTagForm();
          await loadTagsForSelectedPlc();
        } else {
          showStatus((await resp.text()) || "Löschen fehlgeschlagen.", true);
        }
      }

      tagForm.addEventListener("submit", async (e) => {
        e.preventDefault();
        clearStatus();
        const plcId = plcSelect.value;
        if (!plcId) {
          showStatus("Bitte zuerst eine SPS auswählen.", true);
          return;
        }

        const payload = {
          name: document.getElementById("tagName").value.trim(),
          node_id: document.getElementById("tagNodeId").value.trim(),
          data_type: document.getElementById("tagDataType").value,
          deadband: parseFloat(document.getElementById("tagDeadband").value),
          sampling_interval_ms: parseInt(document.getElementById("tagInterval").value, 10),
          log_enabled: document.getElementById("tagLogEnabled").checked,
        };

        const tagId = editTagId.value;
        const resp = tagId
          ? await apiFetch(`/api/tags/${tagId}`, { method: "PUT", body: JSON.stringify(payload) })
          : await apiFetch(`/api/plcs/${plcId}/tags`, { method: "POST", body: JSON.stringify(payload) });

        if (resp.ok) {
          showStatus(tagId ? `Tag #${tagId} aktualisiert.` : `Tag '${payload.name}' angelegt.`);
          resetTagForm();
          await loadTagsForSelectedPlc();
        } else {
          showStatus((await resp.text()) || "Speichern fehlgeschlagen.", true);
        }
      });

      plcSelect.addEventListener("change", () => {
        resetTagForm();
        resetBrowseStack();
        loadTagsForSelectedPlc();
      });
      document.getElementById("refreshTagsBtn").addEventListener("click", loadTagsForSelectedPlc);
      document.getElementById("browseRootBtn").addEventListener("click", () => {
        resetBrowseStack();
        browseNode("i=85", "Objects (i=85)");
      });
      document.getElementById("browseUpBtn").addEventListener("click", () => {
        if (browseStack.length > 1) {
          browseStack.pop();
          const prev = browseStack[browseStack.length - 1];
          browseNode(prev.nodeId, prev.label);
        }
      });
      document.getElementById("browseRefreshBtn").addEventListener("click", () => {
        const cur = browseStack[browseStack.length - 1];
        browseNode(cur.nodeId, cur.label);
      });
      cancelEditTagBtn.addEventListener("click", resetTagForm);

      async function onAuthenticated() {
        await loadPlcDropdown();
      }
    "##;

    render_admin_page("Tags-Verwaltung", "tags", main_html, page_script)
}
