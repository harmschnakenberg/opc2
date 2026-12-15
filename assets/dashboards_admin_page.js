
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
    try { parsed = JSON.parse(d.widgets_json); } catch (_) { }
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
        try { const arr = JSON.parse(d.widgets_json); if (Array.isArray(arr)) count = arr.length; } catch (_) { }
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

