const chartsBody = document.getElementById("chartsBody");
const chartForm = document.getElementById("chartForm");
const editChartId = document.getElementById("editChartId");
const chartFormTitle = document.getElementById("chartFormTitle");
const cancelEditChartBtn = document.getElementById("cancelEditChartBtn");
const chartTagPicker = document.getElementById("chartTagPicker");

let availableTags = []; // [{ id, name, data_type, plcName }]
let tagNameById = {};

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

async function loadAvailableTags() {
    const plcResp = await apiFetch("/api/plcs");
    if (!plcResp.ok) return;
    const plcs = await plcResp.json();
    const collected = [];
    const map = {};

    for (const plc of plcs) {
        const tResp = await apiFetch(`/api/plcs/${plc.id}/tags`);
        if (!tResp.ok) continue;
        const tags = await tResp.json();
        for (const t of tags) {
            collected.push({ ...t, plcName: plc.name });
            map[t.id] = t.name;
        }
    }
    availableTags = collected;
    tagNameById = map;
    renderTagPicker([]);
}

function renderTagPicker(selectedIds) {
    const selectedSet = new Set((selectedIds || []).map(Number));
    chartTagPicker.innerHTML = "";
    if (availableTags.length === 0) {
        chartTagPicker.innerHTML = `<span class="muted">Keine Tags konfiguriert.</span>`;
        return;
    }
    for (const t of availableTags) {
        const lbl = document.createElement("label");
        lbl.style.cssText = "display:flex; align-items:center; gap:0.5rem; padding:0.25rem 0; color:var(--text); cursor:pointer;";
        const cb = document.createElement("input");
        cb.type = "checkbox";
        cb.value = String(t.id);
        cb.checked = selectedSet.has(Number(t.id));
        cb.style.cssText = "width:auto; margin:0;";
        lbl.appendChild(cb);
        const span = document.createElement("span");
        span.innerHTML = `<strong>${escapeHtml(t.name)}</strong> <span class="muted">(${escapeHtml(t.plcName)} · ${escapeHtml(t.data_type)})</span>`;
        lbl.appendChild(span);
        chartTagPicker.appendChild(lbl);
    }
}

function getSelectedChartTagIds() {
    return [...chartTagPicker.querySelectorAll('input[type="checkbox"]:checked')].map((cb) =>
        parseInt(cb.value, 10)
    );
}

function resetChartForm() {
    chartForm.reset();
    editChartId.value = "";
    document.getElementById("chartDefaultHours").value = "8";
    chartFormTitle.textContent = "Neues Chart anlegen";
    cancelEditChartBtn.classList.add("hidden");
    renderTagPicker([]);
}

function startEditChart(c) {
    editChartId.value = c.id;
    document.getElementById("chartTitle").value = c.title;
    let ids = [];
    try { ids = JSON.parse(c.tag_ids_json); } catch (_) { }
    renderTagPicker(Array.isArray(ids) ? ids : []);
    document.getElementById("chartDefaultHours").value = c.default_range_hours;
    chartFormTitle.textContent = `Chart #${c.id} bearbeiten`;
    cancelEditChartBtn.classList.remove("hidden");
}

async function loadCharts() {
    const resp = await apiFetch("/api/charts");
    if (!resp.ok) {
        showStatus("Charts konnten nicht geladen werden (" + http_status_text(resp.status) + ").", true);
        return;
    }
    const charts = await resp.json();
    chartsBody.innerHTML = "";
    if (!Array.isArray(charts) || charts.length === 0) {
        chartsBody.innerHTML = `<tr><td colspan="6" class="muted">Noch keine Charts parametriert.</td></tr>`;
        return;
    }
    for (const c of charts) {
        const tr = document.createElement("tr");
        tr.innerHTML = `
            <td>${c.id}</td>
            <td>${escapeHtml(c.title)}</td>
            <td><code>${escapeHtml(c.tag_ids_json)}</code></td>
            <td>${c.default_range_hours} h</td>
            <td><a href="/chart/${c.id}"><code>/chart/${c.id}</code></a></td>
            <td class="actions">
              <button class="secondary small" data-edit="${c.id}" type="button">Bearbeiten</button>
              <button class="danger" data-del="${c.id}" type="button">Löschen</button>
            </td>
          `;
        tr.querySelector("button[data-edit]").addEventListener("click", () => startEditChart(c));
        tr.querySelector("button[data-del]").addEventListener("click", () => deleteChart(c));
        chartsBody.appendChild(tr);
    }
    applyChartDashboardRolePermissions();
}

async function deleteChart(c) {
    if (!confirm(`Chart '${c.title}' (ID ${c.id}) löschen?`)) return;
    const resp = await apiFetch(`/api/charts/${c.id}`, { method: "DELETE" });
    if (resp.status === 204) {
        showStatus(`Chart '${c.title}' gelöscht.`);
        if (editChartId.value === String(c.id)) resetChartForm();
        await loadCharts();
    } else {
        showStatus((await resp.text()) || "Löschen fehlgeschlagen.", true);
    }
}

chartForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    clearStatus();
    const tagIds = getSelectedChartTagIds();
    if (tagIds.length === 0) {
        showStatus("Bitte mindestens einen Tag auswählen.", true);
        return;
    }

    const payload = {
        title: document.getElementById("chartTitle").value.trim(),
        tag_ids: tagIds,
        default_range_hours: parseInt(document.getElementById("chartDefaultHours").value, 10),
    };
    const id = editChartId.value;
    const resp = id
        ? await apiFetch(`/api/charts/${id}`, { method: "PUT", body: JSON.stringify(payload) })
        : await apiFetch("/api/charts", { method: "POST", body: JSON.stringify(payload) });

    if (resp.ok) {
        showStatus("Chart-Konfiguration gespeichert.");
        resetChartForm();
        await loadCharts();
    } else {
        showStatus((await resp.text()) || "Speichern fehlgeschlagen.", true);
    }
});

document.getElementById("refreshChartsBtn").addEventListener("click", loadCharts);
cancelEditChartBtn.addEventListener("click", resetChartForm);

async function onAuthenticated() {
    await loadAvailableTags();
    await loadCharts();
    applyAdminRolePermissions();
    applyChartDashboardRolePermissions()
}