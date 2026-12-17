const dashboardId = parseInt(window.location.pathname.split("/").filter(Boolean).pop(), 10);
const leaseId = "lease_" + Math.random().toString(36).slice(2) + "_" + Date.now();
const gridBoard = document.getElementById("gridBoard");

let widgets = [];
let latestMap = {};
let tagUnits = {};

function resolveWidgetUnit(w) {
    const tagUnit = w && w.tag_id != null ? tagUnits[w.tag_id] : "";
    if (tagUnit) return tagUnit;
    return w && typeof w.unit === "string" ? w.unit.trim() : "";
}

async function loadTagUnits() {
    const plcResp = await fetch("/api/plcs", { credentials: "same-origin" });
    if (!plcResp.ok) return;
    const plcs = await plcResp.json();
    const map = {};
    for (const plc of plcs) {
        const tResp = await fetch(`/api/plcs/${plc.id}/tags`, { credentials: "same-origin" });
        if (!tResp.ok) continue;
        const tags = await tResp.json();
        for (const t of tags) {
            map[t.id] = typeof t.unit === "string" ? t.unit.trim() : "";
        }
    }
    tagUnits = map;
}

function valueToRatio(v, min, max) {
    const span = Math.max(0.0001, max - min);
    return Math.min(1, Math.max(0, (v - min) / span));
}

function ratioToPoint(ratio, cx, cy, r) {
    const angle = -135 + ratio * 270;
    const rad = (angle - 90) * Math.PI / 180;
    return {
        x: cx + r * Math.cos(rad),
        y: cy + r * Math.sin(rad),
    };
}

function describeArc(cx, cy, r, rStart, rEnd) {
    const a = Math.min(1, Math.max(0, rStart));
    const b = Math.min(1, Math.max(0, rEnd));
    if (b <= a) return "";
    const start = ratioToPoint(a, cx, cy, r);
    const end = ratioToPoint(b, cx, cy, r);
    const sweepDeg = (b - a) * 270;
    const largeArc = sweepDeg > 180 ? 1 : 0;
    return `M ${start.x.toFixed(2)} ${start.y.toFixed(2)} A ${r} ${r} 0 ${largeArc} 1 ${end.x.toFixed(2)} ${end.y.toFixed(2)}`;
}

function resolveLimitValue(fixedVal, limitTagId) {
    if (limitTagId) {
        const entry = latestMap[limitTagId];
        return entry && Number.isFinite(Number(entry.value)) ? Number(entry.value) : null;
    }
    return (fixedVal !== null && fixedVal !== undefined && Number.isFinite(Number(fixedVal)))
        ? Number(fixedVal)
        : null;
}

function gaugeSvg(value, min, max, unit, low, high) {
    const numVal = Number(value);
    const ratio = valueToRatio(numVal, min, max);
    const cx = 100, cy = 92, r = 64;
    const needle = ratioToPoint(ratio, cx, cy, r);

    const lowRatio = low !== null ? valueToRatio(low, min, max) : 0;
    const highRatio = high !== null ? valueToRatio(high, min, max) : 1;

    const baseArc = describeArc(cx, cy, r, 0, 1);
    const lowAlarmArc = lowRatio > 0 ? describeArc(cx, cy, r, 0, lowRatio) : "";
    const highAlarmArc = highRatio < 1 ? describeArc(cx, cy, r, highRatio, 1) : "";

    const isAlarm =
        (low !== null && numVal < low) ||
        (high !== null && numVal > high);

    const needleColor = isAlarm ? "#f87171" : "#38bdf8";
    const valText = Number.isInteger(Number(numVal))
        ? Number(numVal).toFixed(0)
        : Number(numVal).toFixed(2);
    const labelWithUnit = unit ? `${valText} ${unit}` : valText;

    return `
        <svg viewBox="0 0 200 128" width="220" height="140">
          <path d="${baseArc}" fill="none" stroke="#334155" stroke-width="12" stroke-linecap="butt"/>
          ${lowAlarmArc ? `<path d="${lowAlarmArc}" fill="none" stroke="#ef4444" stroke-width="12" stroke-linecap="butt"/>` : ""}
          ${highAlarmArc ? `<path d="${highAlarmArc}" fill="none" stroke="#ef4444" stroke-width="12" stroke-linecap="butt"/>` : ""}
          <line x1="${cx}" y1="${cy}" x2="${needle.x.toFixed(1)}" y2="${needle.y.toFixed(1)}" stroke="${needleColor}" stroke-width="4" stroke-linecap="round"/>
          <circle cx="${cx}" cy="${cy}" r="6" fill="#f1f5f9"/>
          <text x="${cx}" y="122" text-anchor="middle" fill="${needleColor}" font-family="monospace" font-size="13" font-weight="700">${escapeHtml(labelWithUnit)}</text>
        </svg>
      `;
}

function isTruthyBoolValue(entry) {
    if (!entry || entry.value === null || entry.value === undefined) return false;
    if (typeof entry.value === "boolean") return entry.value;
    if (typeof entry.value === "number") return entry.value !== 0;
    const s = String(entry.value).trim().toLowerCase();
    return s === "true" || s === "1" || s === "on" || s === "yes";
}

function renderWidgets() {
    gridBoard.innerHTML = "";
    for (const w of widgets) {
        const entry = latestMap[w.tag_id];
        const val = entry ? entry.value : 0;
        const unit = resolveWidgetUnit(w);
        const effectiveLow = resolveLimitValue(w.low, w.low_tag_id);
        const effectiveHigh = resolveLimitValue(w.high, w.high_tag_id);
        const card = document.createElement("div");
        card.className = "widget-card";

        let bodyHtml;
        if (w.type === "gauge") {
            bodyHtml = gaugeSvg(val, w.min ?? 0, w.max ?? 100, unit, effectiveLow, effectiveHigh);
        } else if (w.type === "indicator") {
            const rawBool = isTruthyBoolValue(entry);
            const active = w.invert_bool ? !rawBool : rawBool;
            const lampCls = active
                ? (w.invert_bool ? "on-alarm" : "on-ok")
                : "";
            const stateLabel = entry
                ? (rawBool ? (w.true_label || "EIN") : (w.false_label || "AUS"))
                : "-";
            const color = active ? (w.invert_bool ? "#f87171" : "#86efac") : "#94a3b8";
            bodyHtml = `
            <div class="lamp-wrap">
              <div class="lamp-circle ${lampCls}"></div>
              <div class="lamp-state-text" style="color:${color};">${escapeHtml(stateLabel)}${unit ? ` · ${escapeHtml(unit)}` : ""}</div>
            </div>
          `;
        } else {
            const formattedVal = entry ? valueToFixedOrInteger(Number(val), 2) : "-";
            bodyHtml = `<div class="widget-val">${escapeHtml(formattedVal)}${unit ? ` ${escapeHtml(unit)}` : ""}</div>`;
        }

        const timePart = entry ? " · " + new Date(entry.timestamp_ms).toLocaleTimeString() : "";
        const unitPart = unit ? ` · ${escapeHtml(unit)}` : "";

        card.innerHTML = `
          <div class="widget-title">${escapeHtml(w.title || ("Tag #" + w.tag_id))}</div>
          ${bodyHtml}
          <div class="muted">Tag #${w.tag_id}${unitPart}${timePart}</div>
        `;
        gridBoard.appendChild(card);
    }
}

function valueToFixedOrInteger(value, decimals) {
    if (Number.isInteger(value)) return value.toFixed(0);
    return value.toFixed(decimals);
}

function escapeHtml(str) {
    return String(str ?? "")
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;");
}

async function sendHeartbeat() {
    await fetch(`/api/dashboards/${dashboardId}/lease`, {
        method: "POST",
        credentials: "same-origin",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ lease_id: leaseId }),
    });
}

function releaseLeaseOnExit() {
    fetch(`/api/dashboards/${dashboardId}/lease?lease_id=${encodeURIComponent(leaseId)}`, {
        method: "DELETE",
        credentials: "same-origin",
        keepalive: true,
    }).catch(() => { });
}

async function pollLiveValues() {
    const ids = [...new Set(
        widgets
            .flatMap((w) => [w.tag_id, w.low_tag_id, w.high_tag_id])
            .filter(Boolean)
    )];
    if (ids.length === 0) return;
    const resp = await fetch(`/api/live-values?tag_ids=${encodeURIComponent(ids.join(","))}`, {
        credentials: "same-origin",
    });
    if (resp.ok) {
        const arr = await resp.json();
        for (const item of arr) {
            latestMap[item.tag_id] = item;
        }
        renderWidgets();
    }
}

window.addEventListener("pagehide", releaseLeaseOnExit);
window.addEventListener("beforeunload", releaseLeaseOnExit);

(async function init() {
    const resp = await fetch(`/api/dashboards/${dashboardId}`, { credentials: "same-origin" });
    if (resp.status === 401) {
        window.location.href = "/admin";
        return;
    }
    if (!resp.ok) {
        document.getElementById("dashTitle").textContent = "Dashboard nicht gefunden";
        return;
    }
    const cfg = await resp.json();
    document.getElementById("dashTitle").textContent = cfg.title;
    document.title = cfg.title + " – Dashboard";
    try { widgets = JSON.parse(cfg.widgets_json) || []; } catch (_) { widgets = []; }
    document.getElementById("dashSub").textContent = `Dashboard #${cfg.id} · Lease ${leaseId}`;

    await loadTagUnits();
    await sendHeartbeat();
    await pollLiveValues();
    setInterval(sendHeartbeat, 8000);
    setInterval(pollLiveValues, 1000);
})();
