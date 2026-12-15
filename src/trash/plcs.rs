/*
 * Listet alle SPS-Verbindungen auf,
 * lädt beim Klick auf „Bearbeiten“ die Werte in das Formular zum Aktualisieren (PUT /api/plcs/:plc_id)
 * und erlaubt das Neuanlegen (POST /api/plcs) sowie Löschen (DELETE /api/plcs/:plc_id):
 */

use super::render_admin_page;
use axum::response::Html;

/// Liefert die HTML-Seite zur Verwaltung der SPS-Verbindungen (`GET /admin/plcs`).
pub(crate) async fn plcs_admin_page() -> Html<String> {
    let main_html: &str = include_str!("../assets/plcs_admin_page.html");
    let page_script: &str = include_str!("../assets/plcs_admin_page.js");
    render_admin_page("SPS-Konfiguration", "plcs", main_html, page_script)

    /*
      let main_html = r##"<!-- html -->
        <section class="card">
          <h2>Konfigurierte SPSen</h2>
          <table>
            <thead>
              <tr>
                <th>ID</th>
                <th>Name</th>
                <th>Endpoint-URL</th>
                <th>Security Policy</th>
                <th>Message Mode</th>
                <th>Benutzer</th>
                <th>Aktionen</th>
              </tr>
            </thead>
            <tbody id="plcsBody"></tbody>
          </table>
        </section>

        <section class="card">
          <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:0.75rem;">
            <h2 id="plcFormTitle" style="margin:0;">Neue SPS anlegen</h2>
            <button id="cancelEditPlcBtn" class="secondary small hidden" type="button">Bearbeitung abbrechen</button>
          </div>
          <form id="plcForm">
            <input id="editPlcId" type="hidden" />
            <div class="grid-1">
              <div>
                <label for="plcName">Name</label>
                <input id="plcName" required placeholder="z. B. Linie 1 S7-1500" />
              </div>
              <div>
                <label for="plcEndpoint">Endpoint-URL</label>
                <input id="plcEndpoint" required placeholder="opc.tcp://192.168.0.10:4840" />
              </div>
              <div>
                <label for="plcPolicy">Security Policy</label>
                <select id="plcPolicy">
                  <option value="None">None (Unsicher)</option>
                  <option value="Basic128Rsa15">Basic128Rsa15 (nicht empfohlen)</option>
                  <option value="Basic256">Basic256 (nicht empfohlen)</option>
                  <option value="Basic256Sha256" selected>Basic256Sha256 (normale Sicherheit)</option>
                  <option value="Aes128Sha256RsaOaep">Aes128Sha256RsaOaep (erweiterte Sicherheit)</option>
                  <option value="Aes256Sha256RsaPss">Aes256Sha256RsaPss (hohe Sicherheit)</option>
                </select>
              </div>
              <div>
                <label for="plcMode">Message Mode</label>
                <select id="plcMode">
                  <option value="None">None (Unsicher)</option>
                  <option value="Sign">Sign (Signatur)</option>
                  <option value="SignAndEncrypt" selected>SignAndEncrypt (Signatur und Verschlüsselung)</option>
                </select>
              </div>
              <div>
                <label for="plcUser">OPC-UA Benutzername (optional)</label>
                <input id="plcUser" autocomplete="off" />
              </div>
              <div>
                <label for="plcPass">OPC-UA Passwort (optional)</label>
                <input id="plcPass" type="password" autocomplete="new-password" />
              </div>
              <div>
                <label for="plcUserCertPath">Benutzerzertifikat-Pfad (optional)</label>
                <input id="plcUserCertPath" placeholder="./pki/user_cert.der" />
              </div>
              <div>
                <label for="plcUserKeyPath">Privater Schlüssel-Pfad (optional)</label>
                <input id="plcUserKeyPath" placeholder="./pki/user_key.pem" />
              </div>
            </div>
            <button id="plcSubmitBtn" type="submit">SPS anlegen</button>
          </form>
        </section>
      "##;
    */
    /*
    let page_script = r##"//js
      const plcsBody = document.getElementById("plcsBody");
      const plcForm = document.getElementById("plcForm");
      const editPlcId = document.getElementById("editPlcId");
      const plcFormTitle = document.getElementById("plcFormTitle");
      const plcSubmitBtn = document.getElementById("plcSubmitBtn");
      const cancelEditPlcBtn = document.getElementById("cancelEditPlcBtn");

      let plcsCache = [];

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

      function resetPlcForm() {
        plcForm.reset();
        editPlcId.value = "";
        plcFormTitle.textContent = "Neue SPS anlegen";
        plcSubmitBtn.textContent = "SPS anlegen";
        cancelEditPlcBtn.classList.add("hidden");
        document.getElementById("plcUserCertPath").value = "";
        document.getElementById("plcUserKeyPath").value = "";
      }

      function startEditPlc(plc) {
        editPlcId.value = plc.id;
        document.getElementById("plcName").value = plc.name;
        document.getElementById("plcEndpoint").value = plc.endpoint_url;
        document.getElementById("plcPolicy").value = plc.security_policy;
        document.getElementById("plcMode").value = plc.message_mode;
        document.getElementById("plcUser").value = plc.username || "";
        document.getElementById("plcPass").value = plc.password || "";
        document.getElementById("plcUserCertPath").value = plc.user_cert_path || "";
        document.getElementById("plcUserKeyPath").value = plc.user_private_key_path || "";
        plcFormTitle.textContent = `SPS #${plc.id} bearbeiten`;
        plcSubmitBtn.textContent = "Änderungen speichern";
        cancelEditPlcBtn.classList.remove("hidden");
        plcForm.scrollIntoView({ behavior: "smooth" });
      }

      async function loadPlcs() {
        const resp = await apiFetch("/api/plcs");
        if (!resp.ok) {
          showStatus("SPS-Liste konnte nicht geladen werden (" + resp.status + ").", true);
          return;
        }
        plcsCache = await resp.json();
        plcsBody.innerHTML = "";
        if (plcsCache.length === 0) {
          plcsBody.innerHTML = `<tr><td colspan="7" class="muted">Keine SPSen konfiguriert.</td></tr>`;
          return;
        }
        for (const plc of plcsCache) {
          const tr = document.createElement("tr");
          tr.innerHTML = `
            <td>${plc.id}</td>
            <td>${escapeHtml(plc.name)}</td>
            <td><code>${escapeHtml(plc.endpoint_url)}</code></td>
            <td>${escapeHtml(plc.security_policy)}</td>
            <td>${escapeHtml(plc.message_mode)}</td>
            <td>${plc.username ? escapeHtml(plc.username) : '<span class="muted">-</span>'}</td>
            <td class="actions">
              <a href="/admin/tags?plc_id=${plc.id}"><button class="secondary small" type="button">Tags</button></a>
              <button class="secondary small" data-edit="${plc.id}" type="button">Bearbeiten</button>
              <button class="danger" data-del="${plc.id}" type="button">Löschen</button>
            </td>
          `;
          tr.querySelector("button[data-edit]").addEventListener("click", () => startEditPlc(plc));
          tr.querySelector("button[data-del]").addEventListener("click", () => deletePlc(plc));
          plcsBody.appendChild(tr);
        }

        applyAdminRolePermissions();
      }

      async function deletePlc(plc) {
        if (!confirm(`SPS '${plc.name}' (ID ${plc.id}) inklusive aller zugehörigen Tags löschen?`)) return;
        clearStatus();
        const resp = await apiFetch(`/api/plcs/${plc.id}`, { method: "DELETE" });
        if (resp.status === 204) {
          showStatus(`SPS '${plc.name}' wurde gelöscht.`);
          if (editPlcId.value === String(plc.id)) resetPlcForm();
          await loadPlcs();
        } else {
          showStatus((await resp.text()) || "Löschen fehlgeschlagen.", true);
        }
      }

      plcForm.addEventListener("submit", async (e) => {
        e.preventDefault();
        clearStatus();
        const usernameRaw = document.getElementById("plcUser").value.trim();
        const passwordRaw = document.getElementById("plcPass").value;
        const certVal = document.getElementById("plcUserCertPath").value.trim();
        const keyVal = document.getElementById("plcUserKeyPath").value.trim();

        const payload = {
                name: document.getElementById("plcName").value.trim(),
                endpoint_url: document.getElementById("plcEndpoint").value.trim(),
                security_policy: document.getElementById("plcPolicy").value,
                message_mode: document.getElementById("plcMode").value,
                username: usernameRaw === "" ? null : usernameRaw,
                password: passwordRaw === "" ? null : passwordRaw,
                user_cert_path: certVal === "" ? null : certVal,
                user_private_key_path: keyVal === "" ? null : keyVal,
        };

        const id = editPlcId.value;
        const resp = id
          ? await apiFetch(`/api/plcs/${id}`, { method: "PUT", body: JSON.stringify(payload) })
          : await apiFetch("/api/plcs", { method: "POST", body: JSON.stringify(payload) });

        if (resp.ok) {
          showStatus(id ? `SPS #${id} aktualisiert.` : `SPS '${payload.name}' angelegt.`);
          resetPlcForm();
          await loadPlcs();
        } else {
          showStatus((await resp.text()) || "Speichern fehlgeschlagen.", true);
        }
      });

      cancelEditPlcBtn.addEventListener("click", resetPlcForm);

      async function onAuthenticated() {

        await loadPlcs();
        applyAdminRolePermissions();
      }
    "##;
    */
}
