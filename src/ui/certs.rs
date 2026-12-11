use super::render_admin_page;
use axum::response::Html;

/// Liefert die HTML-Seite zur Verwaltung der OPC-UA-Zertifikate (`GET /admin/certs`).
pub(crate) async fn certs_admin_page() -> Html<String> {
    let main_html = r##"<!-- html -->
      <div class="grid-2">
        <section class="card">
          <h2>Eigenes Client-Zertifikat</h2>
          <p class="muted">
            Lade das vom OPC-UA-Logger erzeugte Client-Zertifikat (<code>client_cert.der</code>) herunter,
            um es auf der SPS / dem OPC-UA-Server als vertrauenswürdig zu hinterlegen.
          </p>
          <a href="/api/certs/client" download="client_cert.der">
            <button type="button">Client-Zertifikat herunterladen (.der)</button>
          </a>
        </section>

        <section class="card">
          <h2>Server-Zertifikat hochladen</h2>
          <p class="muted">
            Lade das Zertifikat des OPC-UA-Servers (max. 64 KB) hoch, um es direkt im
            <code>trusted</code>-Store abzulegen.
          </p>
          <form id="uploadCertForm">
            <label for="serverCertFile">Zertifikatsdatei (.der / .cer / .pem)</label>
            <input id="serverCertFile" type="file" accept=".der,.cer,.crt,.pem" required />
            <button type="submit">Hochladen &amp; vertrauen</button>
          </form>
        </section>
      </div>

      <section class="card">
        <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:0.75rem;">
          <h2 style="margin:0;">Abgelehnte Server-Zertifikate (<code>./pki/rejected</code>)</h2>
          <button id="refreshRejectedBtn" class="secondary small" type="button">Aktualisieren</button>
        </div>
        <table>
          <thead>
            <tr>
              <th>Dateiname</th>
              <th>Größe</th>
              <th>Zeitstempel (UTC)</th>
              <th>Aktion</th>
            </tr>
          </thead>
          <tbody id="rejectedBody"></tbody>
        </table>
      </section>
    "##;

    let page_script = r##"//js
      const rejectedBody = document.getElementById("rejectedBody");
/*
      function http_status_text(status_code) {
        switch (status_code) {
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
        }
      }
      */

      function formatDate(ms) {
        if (!ms) return "-";
        return new Date(ms).toISOString().replace("T", " ").slice(0, 19);
      }

      async function loadRejectedCerts() {
        const resp = await apiFetch("/api/certs/rejected");
        if (!resp.ok) {
          showStatus("Abgelehnte Zertifikate konnten nicht geladen werden (" + http_status_text(resp.status) + ").", true);
          return;
        }
        const items = await resp.json();
        rejectedBody.innerHTML = "";
        if (items.length === 0) {
          rejectedBody.innerHTML = `<tr><td colspan="4" class="muted">Keine abgelehnten Zertifikate vorhanden.</td></tr>`;
          return;
        }
        for (const item of items) {
          const tr = document.createElement("tr");
          tr.innerHTML = `
            <td><code>${escapeHtml(item.file_name)}</code></td>
            <td>${item.size_bytes} Bytes</td>
            <td>${formatDate(item.modified_ms)}</td>
            <td><button class="small" data-trust="${escapeHtml(item.file_name)}">Vertrauen</button></td>
          `;
          tr.querySelector("button[data-trust]").addEventListener("click", () => trustCert(item.file_name));
          rejectedBody.appendChild(tr);
        }
      }

      async function trustCert(fileName) {
        clearStatus();
        const resp = await apiFetch(`/api/certs/rejected/${encodeURIComponent(fileName)}/trust`, {
          method: "POST",
        });
        if (resp.ok) {
          showStatus(`Zertifikat '${fileName}' wurde in den Trusted-Store verschoben.`);
          await loadRejectedCerts();
        } else {
          showStatus((await resp.text()) || "Freigabe fehlgeschlagen.", true);
        }
      }

      document.getElementById("uploadCertForm").addEventListener("submit", async (e) => {
        e.preventDefault();
        clearStatus();
        const fileInput = document.getElementById("serverCertFile");
        const file = fileInput.files[0];
        if (!file) return;

        const buffer = await file.arrayBuffer();
        const resp = await apiFetch("/api/certs/server", {
          method: "POST",
          headers: { "Content-Type": "application/octet-stream" },
          body: buffer,
        });
        if (resp.status === 201) {
          fileInput.value = "";
          showStatus(`Server-Zertifikat '${file.name}' erfolgreich hochgeladen.`);
          await loadRejectedCerts();
        } else {
          showStatus((await resp.text()) || "Upload fehlgeschlagen.", true);
        }
      });

      document.getElementById("refreshRejectedBtn").addEventListener("click", loadRejectedCerts);

      async function onAuthenticated() {
        await loadRejectedCerts();
      }
    "##;

    render_admin_page("Zertifikatsverwaltung", "certs", main_html, page_script)
}
