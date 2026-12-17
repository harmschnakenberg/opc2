const chartsBody = document.getElementById("chartsBody");
const chartForm = document.getElementById("chartForm");
const editChartId = document.getElementById("editChartId");
const chartFormTitle = document.getElementById("chartFormTitle");
const cancelEditChartBtn = document.getElementById("cancelEditChartBtn");
const chartTagPicker = document.getElementById("chartTagPicker");

const DEFAULT_CHART_RANGE_HOURS = 8;

let availableTags = []; // [{ id, name, data_type, plcName }]
let tagById = {};
let selectedTagOrder = []; // [tagId, ...] – Reihenfolge bestimmt Z-Ebene (hinten = oben)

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
        const tResp = await apiFetch(`/api/plcs/${plc.id}/tags?log_only=true`);
        if (!tResp.ok) continue;
        const tags = await tResp.json();
        for (const t of tags) {
            const enriched = { ...t, plcName: plc.name };
            collected.push(enriched);
            map[Number(t.id)] = enriched;
        }
    }
    availableTags = collected;
    tagById = map;
    renderTagPicker([]);
}

function moveSelectedTag(index, delta) {
    const target = index + delta;
    if (index < 0 || index >= selectedTagOrder.length) return;
    if (target < 0 || target >= selectedTagOrder.length) return;
    const copy = [...selectedTagOrder];
    const [item] = copy.splice(index, 1);
    copy.splice(target, 0, item);
    renderTagPicker(copy);
}

function renderTagPicker(orderedIds) {
    const validIds = (Array.isArray(orderedIds) ? orderedIds : [])
        .map(Number)
        .filter((id) => Number.isFinite(id) && Boolean(tagById[id]));
    selectedTagOrder = [...new Set(validIds)];
    const selectedSet = new Set(selectedTagOrder);

    chartTagPicker.innerHTML = "";
    if (availableTags.length === 0) {
        chartTagPicker.innerHTML = `<span class="muted">Keine Tags mit aktivem Logging konfiguriert.</span>`;
        return;
    }

    // 1. Ausgewählte Tags in ihrer Z-Reihenfolge (1 = unterste Kurve, N = oberste Kurve)
    if (selectedTagOrder.length > 0) {
        const orderBox = document.createElement("div");
        orderBox.style.cssText = "margin-bottom:0.65rem; padding:0.5rem; border:1px solid var(--border); border-radius:6px;";
        const title = document.createElement("div");
        title.className = "muted";
        title.style.marginBottom = "0.35rem";
        title.textContent = "Reihenfolge der Kurven (unten → oben im Chart):";
        orderBox.appendChild(title);

        selectedTagOrder.forEach((id, idx) => {
            const t = tagById[id];
            const row = document.createElement("div");
            row.style.cssText = "display:flex; justify-content:space-between; align-items:center; gap:0.5rem; padding:0.2rem 0;";

            const info = document.createElement("span");
            info.innerHTML = `<strong>${idx + 1}. ${escapeHtml(t.name)}</strong> <span class="muted">(${escapeHtml(t.plcName)} · ${escapeHtml(t.data_type)})</span>`;

            const btns = document.createElement("span");
            btns.className = "actions";

            const upBtn = document.createElement("button");
            upBtn.type = "button";
            upBtn.className = "secondary small";
            upBtn.textContent = "↑";
            upBtn.title = "Nach hinten / weiter unten legen";
            upBtn.disabled = idx === 0;
            upBtn.addEventListener("click", () => moveSelectedTag(idx, -1));

            const downBtn = document.createElement("button");
            downBtn.type = "button";
            downBtn.className = "secondary small";
            downBtn.textContent = "↓";
            downBtn.title = "Nach vorn / weiter oben legen";
            downBtn.disabled = idx === selectedTagOrder.length - 1;
            downBtn.addEventListener("click", () => moveSelectedTag(idx, 1));

            btns.appendChild(upBtn);
            btns.appendChild(downBtn);
            row.appendChild(info);
            row.appendChild(btns);
            orderBox.appendChild(row);
        });

        chartTagPicker.appendChild(orderBox);
    }

    // 2. Checkbox-Auswahl für alle verfügbaren Tags
    for (const t of availableTags) {
        const idNum = Number(t.id);
        const lbl = document.createElement("label");
        lbl.style.cssText = "display:flex; align-items:center; gap:0.5rem; padding:0.25rem 0; color:var(--text); cursor:pointer;";
        const cb = document.createElement("input");
        cb.type = "checkbox";
        cb.value = String(idNum);
        cb.checked = selectedSet.has(idNum);
        cb.style.cssText = "width:auto; margin:0;";
        cb.addEventListener("change", () => {
            const next = [...selectedTagOrder];
            if (cb.checked) {
                if (!next.includes(idNum)) next.push(idNum);
            } else {
                const pos = next.indexOf(idNum);
                if (pos !== -1) next.splice(pos, 1);
            }
            renderTagPicker(next);
        });
        lbl.appendChild(cb);
        const span = document.createElement("span");
        span.innerHTML = `<strong>${escapeHtml(t.name)}</strong> <span class="muted">(${escapeHtml(t.plcName)} · ${escapeHtml(t.data_type)})</span>`;
        lbl.appendChild(span);
        chartTagPicker.appendChild(lbl);
    }
}

function getSelectedChartTagIds() {
    return [...selectedTagOrder];
}

function resetChartForm() {
    chartForm.reset();
    editChartId.value = "";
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
            <td>${DEFAULT_CHART_RANGE_HOURS} h</td>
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
        default_range_hours: DEFAULT_CHART_RANGE_HOURS,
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
    applyChartDashboardRolePermissions();
}