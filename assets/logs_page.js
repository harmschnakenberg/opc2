
let activeTab = "active";
window.activeTab = activeTab;

const tabActiveBtn = document.getElementById("tabActiveBtn");
const tabHistoryBtn = document.getElementById("tabHistoryBtn");
const tabSetpointsBtn = document.getElementById("tabSetpointsBtn");

const panelActive = document.getElementById("panelActive");
const panelHistory = document.getElementById("panelHistory");
const panelSetpoints = document.getElementById("panelSetpoints");
const historyCategoryFilters = document.getElementById("historyCategoryFilters");

const filterDesc = document.getElementById("filterDesc");
const filterFrom = document.getElementById("filterFrom");
const filterTo = document.getElementById("filterTo");

const filterActivePrio = document.getElementById("filterActivePrio");
const filterActiveDesc = document.getElementById("filterActiveDesc");
const activeAlarmsBody = document.getElementById("activeAlarmsBody");
const selectAllActive = document.getElementById("selectAllActive");

const filterHistPrio = document.getElementById("filterHistPrio");
const historyAlarmsBody = document.getElementById("historyAlarmsBody");

const filterSpUser = document.getElementById("filterSpUser");
const setpointLogsBody = document.getElementById("setpointLogsBody");

let activeTimeFilterEnabled = false;
let activeAlarmsPollTimer = null;

function stopActiveAlarmsPolling() {
    if (activeAlarmsPollTimer !== null) {
        clearInterval(activeAlarmsPollTimer);
        activeAlarmsPollTimer = null;
    }
}

function startActiveAlarmsPolling() {
    stopActiveAlarmsPolling();
    activeAlarmsPollTimer = setInterval(() => {
        if (document.hidden || activeTab !== "active") return;
        loadActiveAlarmsTab();
    }, 2000);
}
function toLocalInputValue(ms) {
    const d = new Date(ms);
    const pad = (n) => String(n).padStart(2, "0");
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

function setDefaultLast24Hours() {
    const now = Date.now();
    filterFrom.value = toLocalInputValue(now - 24 * 60 * 60 * 1000);
    filterTo.value = toLocalInputValue(now + 60 * 60 * 1000); //'now' in die Zukunft vorverlegen, um falsche Zeitbereiche beim Aktualisieren zu vermeiden.
}

function parseInputMs(inputEl) {
    if (!inputEl.value) return null;
    const t = new Date(inputEl.value).getTime();
    return Number.isFinite(t) ? t : null;
}

function formatTs(ms) {
    if (!ms) return "–";
    return new Date(ms).toLocaleString("de-DE", {
        year: "numeric",
        month: "2-digit",
        day: "2-digit",
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
    });
}

function formatPriority(category) {
    if (category === "alarm_p1") return "1";
    if (category === "alarm_p2") return "2";
    if (category === "event") return "Ereignis";
    return category || "–";
}

function colorClassForLog(category, eventType) {
    if (eventType === "ack") return "log-clr-ack";
    if (eventType === "went") return "log-clr-went";
    if (category === "event" || eventType === "event") return "log-clr-event";
    return "log-clr-came";
}

function setActiveTab(tab) {
    activeTab = tab;
    window.activeTab = tab;
    tabActiveBtn.className = tab === "active" ? "small" : "secondary small";
    tabHistoryBtn.className = tab === "history" ? "small" : "secondary small";
    tabSetpointsBtn.className = tab === "setpoints" ? "small" : "secondary small";

    panelActive.classList.toggle("hidden", tab !== "active");
    panelHistory.classList.toggle("hidden", tab !== "history");
    panelSetpoints.classList.toggle("hidden", tab !== "setpoints");
    historyCategoryFilters.classList.toggle("hidden", tab !== "history");

    if (tab === "active") {
        startActiveAlarmsPolling();
    } else {
        stopActiveAlarmsPolling();
    }

    loadCurrentTab();
}

async function loadActiveAlarmsTab() {
    const topDescQ = filterDesc.value.trim().toLowerCase();
    const activeDescQ = filterActiveDesc.value.trim().toLowerCase();
    const combinedDescQ = [topDescQ, activeDescQ].filter(Boolean);
    const prioQ = filterActivePrio.value;

    const params = new URLSearchParams();
    if (prioQ !== "all") params.set("category", prioQ);
    const queryName = activeDescQ || filterDesc.value.trim();
    if (queryName) params.set("name", queryName);

    const resp = await apiFetch(`/api/logs/alarms/active?${params.toString()}`);
    if (!resp.ok) {
        showStatus((await resp.text()) || "Aktuelle Alarme konnten nicht geladen werden.", true);
        return;
    }

    const list = await resp.json();
    const hasActiveHeader = resp.headers.get("x-has-active-alarms");
    if (
        (hasActiveHeader === "true" || hasActiveHeader === "false") &&
        typeof setAlarmNavIndicator === "function"
    ) {
        setAlarmNavIndicator((Array.isArray(list) ? list : []).length);
    }
    const filtered = (Array.isArray(list) ? list : []).filter((a) => {
        const hay = `${a.tag_name || ""}|${a.message || ""}|${a.node_id || ""}`.toLowerCase();
        if (combinedDescQ.some((q) => !hay.includes(q))) return false;
        return true;
    });

    // Bereits angehakte Tag-IDs vor dem Neuaufbau sichern
    const previouslyCheckedIds = new Set(
        [...activeAlarmsBody.querySelectorAll(".active-alarm-cb:checked")]
            .map((cb) => parseInt(cb.getAttribute("data-tag-id"), 10))
            .filter(Number.isFinite)
    );

    activeAlarmsBody.innerHTML = "";

    if (filtered.length === 0) {
        selectAllActive.checked = false;
        activeAlarmsBody.innerHTML = `<tr><td colspan="5" class="muted">Keine aktuellen Alarme vorhanden.</td></tr>`;
        return;
    }

    for (const a of filtered) {
        const tagIdNum = Number(a.tag_id);
        const isChecked = previouslyCheckedIds.has(tagIdNum);
        const isAck = Boolean(a.acknowledged);
        const rowCls = isAck ? "log-clr-ack" : "log-clr-came";
        const displayTs = isAck && a.ack_timestamp_ms ? a.ack_timestamp_ms : a.came_timestamp_ms;
        const displayUser = isAck ? (a.ack_username || "–") : "–";
        const tooltip = a.node_id ? `Node-ID: ${a.node_id}` : a.tag_name;

        const tr = document.createElement("tr");
        tr.innerHTML = `
            <td><input type="checkbox" class="active-alarm-cb" data-tag-id="${a.tag_id}" ${isChecked ? "checked" : ""} style="width:auto; margin:0;" /></td>
            <td class="${rowCls}">${escapeHtml(formatTs(displayTs))}</td>
            <td class="${rowCls}">${escapeHtml(formatPriority(a.category))}</td>
            <td class="${rowCls}">${escapeHtml(displayUser)}</td>
            <td class="${rowCls}" title="${escapeHtml(tooltip)}">${escapeHtml(a.tag_name)}</td>
          `;
        activeAlarmsBody.appendChild(tr);
    }

    const allRowCbs = [...activeAlarmsBody.querySelectorAll(".active-alarm-cb")];
    selectAllActive.checked = allRowCbs.length > 0 && allRowCbs.every((cb) => cb.checked);
}

async function loadHistoryTab() {
    const topDescQ = filterDesc.value.trim().toLowerCase();
    const histDescQ = filterHistDesc.value.trim().toLowerCase();
    const combinedDescQ = [topDescQ, histDescQ].filter(Boolean);
    const prioSel = filterHistPrio.value;
    const fromMs = parseInputMs(filterFrom);
    const toMs = parseInputMs(filterTo);

    const allowP1 = document.getElementById("catP1").checked;
    const allowP2 = document.getElementById("catP2").checked;
    const allowEvent = document.getElementById("catEvent").checked;

    const params = new URLSearchParams();
    const queryName = histDescQ || filterDesc.value.trim();
    if (queryName) params.set("name", queryName);
    if (fromMs !== null) params.set("from_ms", String(fromMs));
    if (toMs !== null) params.set("to_ms", String(toMs));

    //console.info(`Anfrageparameter: ${params.toString()}`)
    const resp = await apiFetch(`/api/logs/alarms/history?${params.toString()}`);
    if (!resp.ok) {
        showStatus((await resp.text()) || "Historische Einträge konnten nicht geladen werden.", true);
        return;
    }

    const list = await resp.json();
    // console.warn(list);

    const filtered = (Array.isArray(list) ? list : []).filter((row) => {
        const isAck = row.event_type === "ack";
        //if (isAck) { return true; } // Test

        if (row.category === "alarm_p1" && !allowP1) return false;
        if (row.category === "alarm_p2" && !allowP2) return false;
        if (row.category === "event" && !allowEvent) return false;

        if (!isAck) {
            if (prioSel === "1" && row.category !== "alarm_p1") return false;
            if (prioSel === "2" && row.category !== "alarm_p2") return false;
            if (prioSel === "event" && row.category !== "event") return false;
        } else if (prioSel === "event") {
            return false;
        }

        const hay = `${row.tag_name || ""}|${row.message || ""}|${row.category || ""}|${row.event_type || ""}`.toLowerCase();
        //console.info(hay);
        if (combinedDescQ.some((q) => !hay.includes(q))) return false;
        return true;
    });

    historyAlarmsBody.innerHTML = "";
    if (filtered.length === 0) {
        historyAlarmsBody.innerHTML = `<tr><td colspan="4" class="muted">Keine historischen Einträge im gewählten Filter.</td></tr>`;
        return;
    }

    const maxRows = 1000;
    for (const row of filtered.slice(0, maxRows)) {
        const cls = colorClassForLog(row.category, row.event_type);
        const tooltip = row.node_id ? `Node-ID: ${row.node_id}` : row.tag_name;
        const tr = document.createElement("tr");
        tr.innerHTML = `
            <td class="${cls}">${escapeHtml(formatTs(row.timestamp_ms))}</td>
            <td class="${cls}">${escapeHtml(formatPriority(row.category))}</td>
            <td class="${cls}">${escapeHtml(row.username || "–")}</td>
            <td class="${cls}" title="${escapeHtml(tooltip)}">${escapeHtml(row.tag_name)}</td>
          `;
        historyAlarmsBody.appendChild(tr);
    }

    if (Array.isArray(list) && list.length > maxRows) {
        const tr = document.createElement("tr");
        tr.innerHTML = `<td colspan='4'>${list.length - maxRows} Einträge werden nicht mehr angezeigt.</td>`;
    }
}

async function loadSetpointsTab() {
    const descQ = filterDesc.value.trim();
    const userQ = filterSpUser.value.trim().toLowerCase();
    const fromMs = parseInputMs(filterFrom);
    const toMs = parseInputMs(filterTo);

    const params = new URLSearchParams();
    if (descQ) params.set("name", descQ);
    if (fromMs !== null) params.set("from_ms", String(fromMs));
    if (toMs !== null) params.set("to_ms", String(toMs));

    const resp = await apiFetch(`/api/logs/setpoints?${params.toString()}`);
    if (!resp.ok) {
        showStatus((await resp.text()) || "Sollwertänderungen konnten nicht geladen werden.", true);
        return;
    }

    const list = await resp.json();
    const filtered = (Array.isArray(list) ? list : []).filter((r) => {
        const actor = r.username ? r.username : (r.source || "plc");
        if (userQ && !actor.toLowerCase().includes(userQ)) return false;
        return true;
    });

    setpointLogsBody.innerHTML = "";
    if (filtered.length === 0) {
        setpointLogsBody.innerHTML = `<tr><td colspan="5" class="muted">Keine Sollwertänderungen gefunden.</td></tr>`;
        return;
    }

    for (const r of filtered) {
        const unitStr = r.unit ? ` ${r.unit}` : "";
        const oldStr = r.old_value !== null && r.old_value !== undefined ? `${r.old_value}${unitStr}` : "–";
        const newStr = `${r.new_value}${unitStr}`;
        const actorStr = r.username ? `${r.username} (UI)` : (r.source || "plc");

        const tr = document.createElement("tr");
        tr.innerHTML = `
            <td><span class="log-clr-setpoint">${escapeHtml(formatTs(r.timestamp_ms))}</span></td>
            <td><span class="log-clr-setpoint">${escapeHtml(r.tag_name)}</span></td>
            <td><span class="log-clr-setpoint">${escapeHtml(oldStr)}</span></td>
            <td><span class="log-clr-setpoint">${escapeHtml(newStr)}</span></td>
            <td><span class="log-clr-setpoint">${escapeHtml(actorStr)}</span></td>
          `;
        setpointLogsBody.appendChild(tr);
    }
}

async function loadCurrentTab() {
    if (activeTab === "active") {
        await loadActiveAlarmsTab();
    } else if (activeTab === "history") {
        await loadHistoryTab();
    } else {
        await loadSetpointsTab();
    }
    if (typeof refreshAlarmNavIndicator === "function") {
        await refreshAlarmNavIndicator();
    }
}

document.getElementById("ackSelectedBtn").addEventListener("click", async () => {
    clearStatus();
    const checked = [...document.querySelectorAll(".active-alarm-cb:checked")];
    const tagIds = checked.map((cb) => parseInt(cb.getAttribute("data-tag-id"), 10)).filter(Number.isFinite);
    if (tagIds.length === 0) {
        showStatus("Bitte mindestens einen aktuellen Alarm ankreuzen.", true);
        return;
    }

    const resp = await apiFetch("/api/logs/alarms/ack", {
        method: "POST",
        body: JSON.stringify({ tag_ids: tagIds }),
    });
    if (resp.ok) {
        const data = await resp.json();
        showStatus(`${data.acknowledged_count} Alarm(e) quittiert.`);
        await loadCurrentTab();
    } else {
        showStatus((await resp.text()) || "Quittierung fehlgeschlagen.", true);
    }
});

selectAllActive.addEventListener("change", () => {
    document.querySelectorAll(".active-alarm-cb").forEach((cb) => {
        cb.checked = selectAllActive.checked;
    });
});

tabActiveBtn.addEventListener("click", () => setActiveTab("active"));
tabHistoryBtn.addEventListener("click", () => setActiveTab("history"));
tabSetpointsBtn.addEventListener("click", () => setActiveTab("setpoints"));

document.getElementById("applyFiltersBtn").addEventListener("click", () => {
    loadCurrentTab();
});
document.getElementById("refreshLogsBtn").addEventListener("click", loadCurrentTab);
document.getElementById("reset24hBtn").addEventListener("click", () => {
    activeTimeFilterEnabled = false;
    setDefaultLast24Hours();
    loadCurrentTab();
});

filterDesc.addEventListener("input", loadCurrentTab);
filterActivePrio.addEventListener("change", loadActiveAlarmsTab);
filterActiveDesc.addEventListener("input", loadActiveAlarmsTab);
filterHistPrio.addEventListener("change", loadHistoryTab);
//filterHistDesc.addEventListener("input", loadHistoryTab);
filterSpUser.addEventListener("input", loadSetpointsTab);
document.getElementById("catP1").addEventListener("change", loadHistoryTab);
document.getElementById("catP2").addEventListener("change", loadHistoryTab);
document.getElementById("catEvent").addEventListener("change", loadHistoryTab);

async function initializeLogsPage() {
    setDefaultLast24Hours();
    await loadCurrentTab();
    await refreshAlarmNavIndicator();
    if (activeTab === "active") {
        startActiveAlarmsPolling();
    }
}

initializeLogsPage();
