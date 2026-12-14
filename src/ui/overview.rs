use super::render_admin_page;
use axum::response::Html;

/// Liefert die Start-/Übersichtsseite für den Admin-Bereich (`GET /admin`).
pub(crate) async fn admin_overview_page() -> Html<String> {
    let main_html = r##"<!-- html -->
      <div class="grid-2">
        <section class="card">
          <h2>Benutzerstatus</h2>
          <dl id="userStatusList" style="margin:0;">
            <div style="display:flex; justify-content:space-between; padding:0.35rem 0; border-bottom:1px solid var(--border);">
              <dt class="muted">Benutzername</dt>
              <dd id="metaUsername" style="margin:0; font-weight:600;">-</dd>
            </div>
            <div style="display:flex; justify-content:space-between; padding:0.35rem 0; border-bottom:1px solid var(--border);">
              <dt class="muted">Benutzer-ID</dt>
              <dd id="metaUserId" style="margin:0;">-</dd>
            </div>
            <div style="display:flex; justify-content:space-between; padding:0.35rem 0;">
              <dt class="muted">Rolle</dt>
              <dd id="metaRole" style="margin:0;"><code>-</code></dd>
            </div>
          </dl>
        </section>

        <section class="card">
          <h2>Systemstatus</h2>
          <dl style="margin:0;">
            <div style="display:flex; justify-content:space-between; padding:0.35rem 0; border-bottom:1px solid var(--border);">
              <dt class="muted">HTTPS-Transport</dt>
              <dd style="margin:0;"><code>TLS (rustls / aws-lc-rs)</code></dd>
            </div>
            <div style="display:flex; justify-content:space-between; padding:0.35rem 0; border-bottom:1px solid var(--border);">
              <dt class="muted">Konfigurierte SPSen</dt>
              <dd id="sysPlcCount" style="margin:0; font-weight:600;">-</dd>
            </div>
            <div style="display:flex; justify-content:space-between; padding:0.35rem 0;">
              <dt class="muted">Abgelehnte Zertifikate</dt>
              <dd id="sysRejectedCount" style="margin:0; font-weight:600;">-</dd>
            </div>
          </dl>
        </section>
      </div>

      <section class="card">
        <h2>Admin-Bereiche</h2>
        <div class="grid-2">
          <div>
            <strong>SPS-Konfiguration</strong>
            <p class="muted" style="margin:0.25rem 0 0.6rem 0;">
              OPC-UA-Endpunkte, Security Policies, Message Modes und Zugangsdaten verwalten.
            </p>
            <a href="/admin/plcs"><button class="small" type="button">Zu den SPSen</button></a>
          </div>
          <div>
            <strong>Tags-Verwaltung</strong>
            <p class="muted" style="margin:0.25rem 0 0.6rem 0;">
              Messpunkte je SPS anlegen, Node-IDs, Datentypen, Deadbands und Intervalle pflegen.
            </p>
            <a href="/admin/tags"><button class="small" type="button">Zu den Tags</button></a>
          </div>
          <div>
            <strong>Zertifikate</strong>
            <p class="muted" style="margin:0.25rem 0 0.6rem 0;">
              Eigenes Client-Zertifikat laden, Server-Zertifikate hochladen oder abgelehnte freigeben.
            </p>
            <a href="/admin/certs"><button class="small" type="button">Zu den Zertifikaten</button></a>
          </div>
          <div>
            <strong>Benutzerverwaltung</strong>
            <p class="muted" style="margin:0.25rem 0 0.6rem 0;">
              Benutzerkonten anlegen oder löschen sowie das eigene Passwort ändern.
            </p>
            <a href="/admin/users"><button class="small" type="button">Zu den Benutzern</button></a>
          </div>
        </div>
      </section>

      <section class="card">
        <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:0.75rem;">
          <h2 style="margin:0;">Aktuelle Systembenachrichtigungen</h2>
          <button id="refreshOverviewBtn" class="secondary small" type="button">Aktualisieren</button>
        </div>
        <table>
          <thead>
            <tr>
              <th>Zeit (UTC)</th>
              <th>Schweregrad</th>
              <th>Meldung</th>
            </tr>
          </thead>
          <tbody id="notificationsBody"></tbody>
        </table>
      </section>
    "##;

    let page_script = r##"//js
      const metaUsername = document.getElementById("metaUsername");
      const metaUserId = document.getElementById("metaUserId");
      const metaRole = document.getElementById("metaRole");
      const sysPlcCount = document.getElementById("sysPlcCount");
      const sysRejectedCount = document.getElementById("sysRejectedCount");
      const notificationsBody = document.getElementById("notificationsBody");

      function formatTs(val) {
        if (!val) return "-";
        const ms = typeof val === "number" ? val : Date.parse(val);
        if (Number.isNaN(ms)) return String(val);
        return new Date(ms).toISOString().replace("T", " ").slice(0, 19);
      }

      async function loadSystemOverview() {
        if (currentUser) {
          metaUsername.textContent = currentUser.username;
          metaUserId.textContent = String(currentUser.id);
          metaRole.innerHTML = `<code>${escapeHtml(currentUser.role)}</code>`;
        }

        const [plcsResp, rejectedResp, notifResp] = await Promise.all([
          apiFetch("/api/plcs"),
          apiFetch("/api/certs/rejected"),
          apiFetch("/api/notifications"),
        ]);

        if (plcsResp.ok) {
          const plcs = await plcsResp.json();
          sysPlcCount.textContent = String(Array.isArray(plcs) ? plcs.length : 0);
        } else {
          sysPlcCount.textContent = "Fehler (" + plcsResp.status + ")";
        }

        if (rejectedResp.ok) {
          const rejected = await rejectedResp.json();
          sysRejectedCount.textContent = String(Array.isArray(rejected) ? rejected.length : 0);
        } else {
          sysRejectedCount.textContent = "Fehler (" + rejectedResp.status + ")";
        }

        notificationsBody.innerHTML = "";
        if (!notifResp.ok) {
          notificationsBody.innerHTML = `<tr><td colspan="3" class="muted">Benachrichtigungen konnten nicht geladen werden (${notifResp.status}).</td></tr>`;
          return;
        }

        const notifications = await notifResp.json();
        const notificationsCount = Array.isArray(notifications) ? notifications.length : 0;
        const recent = Array.isArray(notifications) ? notifications.slice(-10).reverse() : [];
        if (recent.length === 0) {
          notificationsBody.innerHTML = `<tr><td colspan="3" class="muted">Keine Systembenachrichtigungen vorhanden.</td></tr>`;
          return;
        }

        for (const n of recent) {
          const tr = document.createElement("tr");
          const ts = n.timestamp_ms ?? n.created_at_ms ?? n.timestamp ?? null;
          let level;
          switch (n.level ?? n.severity) {
            case "info":
              level = "Info";
              break;
            case "warning":
              level = "Warnung";
              break;
            case "error":
              level = "Fehler";
              break;
            default:
              level = "Info";
          }
          
          tr.innerHTML = `
            <td>${escapeHtml(formatTs(ts))}</td>
            <td><code>${escapeHtml(level)}</code></td>
          `;
          const messageCell = document.createElement("td");
          const messageText = document.createElement("div");
          messageText.textContent = typeof n.message === "string" ? n.message : "";
          messageCell.appendChild(messageText);

          if (typeof n.action_hint === "string" && n.action_hint.length > 0) {
            const actionHint = document.createElement("div");
            actionHint.className = "muted";
            actionHint.textContent = n.action_hint;
            messageCell.appendChild(actionHint);
          }

          tr.appendChild(messageCell);
          notificationsBody.appendChild(tr);
        }
      }

      document.getElementById("refreshOverviewBtn").addEventListener("click", loadSystemOverview);

      async function onAuthenticated() {
        await loadSystemOverview();
      }
    "##;

    render_admin_page("Übersicht", "overview", main_html, page_script)
}
