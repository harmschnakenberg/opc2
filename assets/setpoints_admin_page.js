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
