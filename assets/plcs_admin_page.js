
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
