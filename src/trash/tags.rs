use super::render_admin_page;
use axum::response::Html;

/// Liefert die HTML-Seite zur Verwaltung der OPC-UA-Tags inkl. Baum-Browser (`GET /admin/tags`).
pub(crate) async fn tags_admin_page() -> Html<String> {
    let main_html: &str = include_str!("../assets/tags_admin_page.html");
    let page_script: &str = include_str!("../assets/tags_admin_page.js");
    render_admin_page("Tags-Verwaltung", "tags", main_html, page_script)

    /*
    let main_html = r##"<!-- html -->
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
                <th>Einheit</th>
                <th>Deadband</th>
                <th>Intervall (ms)</th>
                <th>Logging</th>
                <th>Kategorie</th>
                <th>Schreibrecht</th>
                <th>Aktionen</th>
              </tr>
            </thead>
            <tbody id="tagsBody"></tbody>
          </table>
        </section>

        <section class="card">
          <div style="display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:0.75rem; margin-bottom:0.75rem;">
            <h2 style="margin:0;">OPC-UA Adressraum (Baumansicht)</h2>
            <div class="actions">
              <button id="browseRootBtn" class="secondary small" type="button">Root (Objects) laden</button>
              <button id="expandAllLoadedBtn" class="secondary small" type="button">Geladene ausklappen</button>
              <button id="collapseAllBtn" class="secondary small" type="button">Alle einklappen</button>
            </div>
          </div>

          <div class="grid-2" style="margin-bottom:0.75rem;">
            <div>
              <label for="browseFilterInput">Baum filtern (Name oder Node-ID)</label>
              <input id="browseFilterInput" placeholder="z. B. Temp, DB1 oder ns=3..." style="margin-bottom:0;" />
            </div>
            <div>
              <label for="jumpNodeInput">Direkt zu Node-ID springen</label>
              <div style="display:flex; gap:0.5rem;">
                <input id="jumpNodeInput" placeholder='z. B. ns=3;s="DB1"' style="margin-bottom:0;" />
                <button id="jumpNodeBtn" class="small" type="button" style="white-space:nowrap;">Springen</button>
              </div>
            </div>
          </div>

          <div id="browseTreeBox" style="max-height:680px; overflow-y:auto; border:1px solid var(--border); border-radius:8px; padding:0.6rem; background:var(--panel-2);">
            <div class="muted">Wähle eine SPS und klicke auf „Root (Objects) laden“, um den Baum aufzubauen.</div>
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
                <input id="tagName" required placeholder="z. B. Temperatur Raum 1" />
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
                <label for="tagUnit">Einheit (optional)</label>
                <input id="tagUnit" placeholder="z. B. °C, bar, rpm" />
              </div>
              <div>
                <label for="tagDeadband">Deadband (&ge; 0)</label>
                <input id="tagDeadband" type="number" step="any" min="0" value="0.1" required />
              </div>
              <div>
                <label for="tagInterval">Abtastintervall (ms, min. 10)</label>
                <input id="tagInterval" type="number" step="1" min="10" value="1000" required />
              </div>
              <div>
                <label for="tagLogCategory">Protokoll-Kategorie</label>
                <select id="tagLogCategory">
                  <option value="none" selected>Keine (nur Messwert)</option>
                  <option value="alarm_p1">Alarm Priorität 1 (wichtig, bool)</option>
                  <option value="alarm_p2">Alarm Priorität 2 (unwichtig, bool)</option>
                  <option value="event">Ereignis (bool)</option>
                </select>
              </div>
              <div>
                <label for="tagMinWriteRole">Mindestrolle zum Schreiben</label>
                <select id="tagMinWriteRole">
                  <option value="basic">basic (lockerer)</option>
                  <option value="operator" selected>operator (Standard)</option>
                  <option value="admin">admin (strenger)</option>
                </select>
              </div>
              <div style="display:flex; flex-direction:column; justify-content:center; gap:0.5rem; padding-top:0.5rem;">
                <label style="display:flex; align-items:center; gap:0.5rem; margin:0; color:var(--text); cursor:pointer;">
                  <input id="tagLogEnabled" type="checkbox" checked style="width:auto; margin:0;" />
                  <span>In Datenbank loggen</span>
                </label>
                <label style="display:flex; align-items:center; gap:0.5rem; margin:0; color:var(--text); cursor:pointer;">
                  <input id="tagWritable" type="checkbox" style="width:auto; margin:0;" />
                  <span>Schreibbar in SPS (Sollwert)</span>
                </label>
              </div>
            </div>
            <button id="tagSubmitBtn" type="submit">Tag anlegen</button>
          </form>
        </section>
      "##;
    */
    /*
        let page_script = r##"//js
          const plcSelect = document.getElementById("plcSelect");
          const tagsBody = document.getElementById("tagsBody");
          const tagForm = document.getElementById("tagForm");
          const editTagId = document.getElementById("editTagId");
          const tagFormTitle = document.getElementById("tagFormTitle");
          const tagSubmitBtn = document.getElementById("tagSubmitBtn");
          const cancelEditTagBtn = document.getElementById("cancelEditTagBtn");
          const browseTreeBox = document.getElementById("browseTreeBox");
          const browseFilterInput = document.getElementById("browseFilterInput");
          const jumpNodeInput = document.getElementById("jumpNodeInput");
          const tagDataTypeSelect = document.getElementById("tagDataType");
          const tagLogCategorySelect = document.getElementById("tagLogCategory");

          function syncCategoryAllowedWithDataType() {
            const isBool = tagDataTypeSelect.value === "bool";
            for (const opt of tagLogCategorySelect.options) {
              if (opt.value !== "none") {
                opt.disabled = !isBool;
              }
            }
            if (!isBool && tagLogCategorySelect.value !== "none") {
              tagLogCategorySelect.value = "none";
            }
          }

          tagDataTypeSelect.addEventListener("change", syncCategoryAllowedWithDataType);

          function formatCategoryLabel(cat) {
            switch (String(cat || "none").toLowerCase()) {
              case "alarm_p1": return "Alarm P1";
              case "alarm_p2": return "Alarm P2";
              case "event": return "Ereignis";
              default: return "–";
            }
          }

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

          let rootTreeNodes = [];

          function resetTreeState() {
            rootTreeNodes = [];
            browseTreeBox.innerHTML = `<div class="muted">Wähle eine SPS und klicke auf „Root (Objects) laden“.</div>`;
          }

          function findNodeById(nodes, targetId) {
            for (const n of nodes) {
              if (n.node_id === targetId) return n;
              if (n.children && n.children.length > 0) {
                const found = findNodeById(n.children, targetId);
                if (found) return found;
              }
            }
            return null;
          }

          async function fetchChildrenForNodeId(nodeId) {
            const plcId = plcSelect.value;
            const resp = await apiFetch(`/api/plcs/${plcId}/browse?node_id=${encodeURIComponent(nodeId)}`);
            if (!resp.ok) {
              throw new Error((await resp.text()) || `Browse fehlgeschlagen (${resp.status}).`);
            }
            const rawList = await resp.json();
            return (Array.isArray(rawList) ? rawList : []).map((item) => ({
              ...item,
              expanded: false,
              loaded: false,
              loading: false,
              children: [],
            }));
          }

          async function loadRootTree() {
            const plcId = plcSelect.value;
            if (!plcId) {
              showStatus("Bitte zuerst eine SPS auswählen.", true);
              return;
            }
            clearStatus();
            browseTreeBox.innerHTML = `<div class="muted">Lade Root-Knoten (Objects, i=85)...</div>`;
            try {
              rootTreeNodes = await fetchChildrenForNodeId("i=85");
              renderTree();
            } catch (err) {
              browseTreeBox.innerHTML = `<div class="muted">${escapeHtml(err.message)}</div>`;
              showStatus(err.message, true);
            }
          }

          async function toggleNodeExpand(node) {
            if (node.expanded) {
              node.expanded = false;
              renderTree();
              return;
            }
            if (!node.loaded && !node.loading) {
              node.loading = true;
              renderTree();
              try {
                node.children = await fetchChildrenForNodeId(node.node_id);
                node.loaded = true;
                node.expanded = true;
              } catch (err) {
                showStatus(err.message, true);
              } finally {
                node.loading = false;
                renderTree();
              }
            } else if (node.loaded) {
              node.expanded = true;
              renderTree();
            }
          }

          async function jumpToNodeId(rawNodeId) {
            const target = (rawNodeId || "").trim();
            if (!target) return;
            const plcId = plcSelect.value;
            if (!plcId) {
              showStatus("Bitte zuerst eine SPS auswählen.", true);
              return;
            }
            clearStatus();
            try {
              const children = await fetchChildrenForNodeId(target);
              const existing = findNodeById(rootTreeNodes, target);
              if (existing) {
                existing.children = children;
                existing.loaded = true;
                existing.expanded = true;
              } else {
                rootTreeNodes.unshift({
                  node_id: target,
                  display_name: target,
                  browse_name: target,
                  node_class: "Object",
                  is_variable: false,
                  suggested_data_type: "real",
                  expanded: true,
                  loaded: true,
                  loading: false,
                  children,
                });
              }
              renderTree();
              const el = browseTreeBox.querySelector(`[data-node-id="${CSS.escape(target)}"]`);
              if (el) el.scrollIntoView({ behavior: "smooth", block: "center" });
            } catch (err) {
              showStatus(err.message, true);
            }
          }

          function setExpandedRecursive(nodes, exp) {
            for (const n of nodes) {
              n.expanded = exp;
              if (n.children && n.children.length > 0) {
                setExpandedRecursive(n.children, exp);
              }
            }
          }

          function matchesFilter(node, query) {
            if (!query) return true;
            const q = query.toLowerCase();
            const selfMatch =
              (node.display_name || "").toLowerCase().includes(q) ||
              (node.browse_name || "").toLowerCase().includes(q) ||
              (node.node_id || "").toLowerCase().includes(q);
            if (selfMatch) return true;
            return (node.children || []).some((ch) => matchesFilter(ch, q));
          }

          function applyTagSelectionFromNode(n) {
            const nameInput = document.getElementById("tagName");
            const nodeInput = document.getElementById("tagNodeId");
            nodeInput.value = n.node_id;
            if (!nameInput.value.trim()) {
              nameInput.value = n.display_name;
            }
            const normalizedType = String(n.suggested_data_type || "real").toLowerCase();
            tagDataTypeSelect.value = ["real", "int", "bool"].includes(normalizedType)
              ? normalizedType
              : "real";
            tagDataTypeSelect.dispatchEvent(new Event("change"));
            tagForm.scrollIntoView({ behavior: "smooth" });
            showStatus(`Knoten '${n.display_name}' (${n.node_id}) in das Formular übernommen.`);
          }

          function renderTree() {
            const filterText = browseFilterInput.value.trim();
            const isFiltering = filterText.length > 0;
            browseTreeBox.innerHTML = "";

            if (!rootTreeNodes || rootTreeNodes.length === 0) {
              browseTreeBox.innerHTML = `<div class="muted">Keine Knoten geladen.</div>`;
              return;
            }

            function appendBranch(nodes, depth) {
              for (const n of nodes) {
                if (!matchesFilter(n, filterText)) continue;

                const row = document.createElement("div");
                row.setAttribute("data-node-id", n.node_id);
                row.style.cssText = `
                  display:flex;
                  justify-content:space-between;
                  align-items:center;
                  gap:0.5rem;
                  padding:0.35rem 0.45rem;
                  margin-left:${depth * 18}px;
                  border-left:${depth > 0 ? "1px solid var(--border)" : "none"};
                  border-bottom:1px solid rgba(51,65,85,0.45);
                `;

                const left = document.createElement("div");
                left.style.cssText = "display:flex; align-items:center; gap:0.45rem; flex-wrap:wrap;";

                const expBtn = document.createElement("button");
                expBtn.type = "button";
                expBtn.className = "secondary small";
                expBtn.style.cssText = "padding:0.15rem 0.45rem; font-family:monospace; min-width:26px;";
                if (n.loading) {
                  expBtn.textContent = "…";
                } else if (n.expanded || isFiltering) {
                  expBtn.textContent = "▾";
                } else {
                  expBtn.textContent = "▸";
                }
                expBtn.title = n.expanded ? "Einklappen" : "Unterknoten laden / ausklappen";
                expBtn.addEventListener("click", () => toggleNodeExpand(n));

                const badge = document.createElement("code");
                badge.textContent = n.is_variable ? "VAR" : n.node_class;

                const titleSpan = document.createElement("span");
                titleSpan.innerHTML = `<strong>${escapeHtml(n.display_name)}</strong> <span class="muted"><code>${escapeHtml(n.node_id)}</code></span>`;

                left.appendChild(expBtn);
                left.appendChild(badge);
                left.appendChild(titleSpan);

                const right = document.createElement("div");
                right.className = "actions";

                const focusBtn = document.createElement("button");
                focusBtn.type = "button";
                focusBtn.className = "secondary small";
                focusBtn.textContent = "Als Basis";
                focusBtn.title = "Diesen Knoten als Ausgangspunkt für Sprung/Suche nutzen";
                focusBtn.addEventListener("click", () => {
                  jumpNodeInput.value = n.node_id;
                  if (!n.loaded) toggleNodeExpand(n);
                });
                right.appendChild(focusBtn);

                if (n.is_variable) {
                  const pickBtn = document.createElement("button");
                  pickBtn.type = "button";
                  pickBtn.className = "small";
                  pickBtn.textContent = "Übernehmen";
                  pickBtn.addEventListener("click", () => applyTagSelectionFromNode(n));
                  right.appendChild(pickBtn);
                }

                row.appendChild(left);
                row.appendChild(right);
                browseTreeBox.appendChild(row);

                if ((n.expanded || isFiltering) && n.children && n.children.length > 0) {
                  appendBranch(n.children, depth + 1);
                }
              }
            }

            appendBranch(rootTreeNodes, 0);
          }

          function resetTagForm() {
            tagForm.reset();
            editTagId.value = "";
            document.getElementById("tagUnit").value = "";
            document.getElementById("tagDeadband").value = "0.1";
            document.getElementById("tagInterval").value = "1000";
            tagLogCategorySelect.value = "none";
            document.getElementById("tagMinWriteRole").value = "operator";
            document.getElementById("tagLogEnabled").checked = true;
            document.getElementById("tagWritable").checked = false;
            syncCategoryAllowedWithDataType();
            tagFormTitle.textContent = "Neuen Tag anlegen";
            tagSubmitBtn.textContent = "Tag anlegen";
            cancelEditTagBtn.classList.add("hidden");
          }

          function startEditTag(tag) {
            editTagId.value = tag.id;
            document.getElementById("tagName").value = tag.name;
            document.getElementById("tagNodeId").value = tag.node_id;
            tagDataTypeSelect.value = String(tag.data_type).toLowerCase();
            document.getElementById("tagUnit").value = tag.unit || "";
            document.getElementById("tagDeadband").value = tag.deadband;
            document.getElementById("tagInterval").value = tag.sampling_interval_ms;
            tagLogCategorySelect.value = String(tag.log_category || "none").toLowerCase();
            document.getElementById("tagMinWriteRole").value = (tag.min_write_role || "operator").toLowerCase();
            document.getElementById("tagLogEnabled").checked = tag.log_enabled !== false;
            document.getElementById("tagWritable").checked = Boolean(tag.writable);
            syncCategoryAllowedWithDataType();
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
              tagsBody.innerHTML = `<tr><td colspan="11" class="muted">Bitte zuerst unter „SPS-Konfiguration“ eine SPS anlegen.</td></tr>`;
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
              showStatus("Tags konnten nicht geladen werden (" + http_status_text(resp.status) + ").", true);
              return;
            }
            const tags = await resp.json();
            tagsBody.innerHTML = "";
            if (tags.length === 0) {
              tagsBody.innerHTML = `<tr><td colspan="11" class="muted">Für diese SPS sind noch keine Tags angelegt.</td></tr>`;
              return;
            }
            for (const tag of tags) {
              const tr = document.createElement("tr");
              const logBadge = tag.log_enabled !== false ? "<code>aktiv</code>" : `<span class="muted">aus</span>`;
              const catText = formatCategoryLabel(tag.log_category);
              const catBadge = catText === "–" ? `<span class="muted">–</span>` : `<code>${escapeHtml(catText)}</code>`;
              const writeBadge = tag.writable
                ? `<code>${escapeHtml((tag.min_write_role || "operator").toLowerCase())}</code>`
                : `<span class="muted">readonly</span>`;
              tr.innerHTML = `
                <td>${tag.id}</td>
                <td>${escapeHtml(tag.name)}</td>
                <td><code>${escapeHtml(tag.node_id)}</code></td>
                <td>${escapeHtml(tag.data_type)}</td>
                <td>${escapeHtml(tag.unit || "–")}</td>
                <td>${tag.deadband}</td>
                <td>${tag.sampling_interval_ms}</td>
                <td>${logBadge}</td>
                <td>${catBadge}</td>
                <td>${writeBadge}</td>
                <td class="actions">
                  <button class="secondary small" data-edit="${tag.id}" type="button">Bearbeiten</button>
                  <button class="danger" data-del="${tag.id}" type="button">Löschen</button>
                </td>
              `;
              tr.querySelector("button[data-edit]").addEventListener("click", () => startEditTag(tag));
              tr.querySelector("button[data-del]").addEventListener("click", () => deleteTag(tag));
              tagsBody.appendChild(tr);
            }
            applyAdminRolePermissions();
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

            const rawUnit = document.getElementById("tagUnit").value.trim();
            const minRoleVal = document.getElementById("tagMinWriteRole").value;
            const payload = {
              name: document.getElementById("tagName").value.trim(),
              node_id: document.getElementById("tagNodeId").value.trim(),
              data_type: tagDataTypeSelect.value,
              unit: rawUnit.length > 0 ? rawUnit : null,
              deadband: parseFloat(document.getElementById("tagDeadband").value),
              sampling_interval_ms: parseInt(document.getElementById("tagInterval").value, 10),
              log_enabled: document.getElementById("tagLogEnabled").checked,
              writable: document.getElementById("tagWritable").checked,
              min_write_role: minRoleVal === "operator" ? null : minRoleVal,
              log_category: tagLogCategorySelect.value,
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
            resetTreeState();
            loadTagsForSelectedPlc();
          });
          document.getElementById("refreshTagsBtn").addEventListener("click", loadTagsForSelectedPlc);
          document.getElementById("browseRootBtn").addEventListener("click", loadRootTree);
          document.getElementById("expandAllLoadedBtn").addEventListener("click", () => {
            setExpandedRecursive(rootTreeNodes, true);
            renderTree();
          });
          document.getElementById("collapseAllBtn").addEventListener("click", () => {
            setExpandedRecursive(rootTreeNodes, false);
            renderTree();
          });
          browseFilterInput.addEventListener("input", renderTree);
          document.getElementById("jumpNodeBtn").addEventListener("click", () => jumpToNodeId(jumpNodeInput.value));
          jumpNodeInput.addEventListener("keydown", (e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              jumpToNodeId(jumpNodeInput.value);
            }
          });
          cancelEditTagBtn.addEventListener("click", resetTagForm);

          async function onAuthenticated() {
            syncCategoryAllowedWithDataType();
            await loadPlcDropdown();
            applyAdminRolePermissions();
          }
        "##;
    */
}
