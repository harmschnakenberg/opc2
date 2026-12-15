const rejectedBody = document.getElementById("rejectedBody");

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