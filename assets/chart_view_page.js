const chartId = parseInt(window.location.pathname.split("/").filter(Boolean).pop(), 10);
const svgHost = document.getElementById("svgHost");
const chartStage = document.getElementById("chartStage");
const chartCursorStartLine = document.getElementById("chartCursorStartLine");
const chartCursorStartBadge = document.getElementById("chartCursorStartBadge");
const chartCursorEndLine = document.getElementById("chartCursorEndLine");
const chartCursorEndBadge = document.getElementById("chartCursorEndBadge");
const legendBox = document.getElementById("legendBox");
const dtStart = document.getElementById("dtStart");
const dtEnd = document.getElementById("dtEnd");
const zoomInBtn = document.getElementById("zoomInBtn");
const zoomOutBtn = document.getElementById("zoomOutBtn");

let chartConfig = null;
let tagIds = [];
let initialStartMs = 0;
let initialEndMs = 1;
let windowStartMs = 0;
let windowEndMs = 1;
let chartRequestId = 0;
let ratioStart = 0.0;
let ratioEnd = 1.0;
let seriesPoints = {}; // tag_id -> [{ts, val}]
let tagNames = {};     // tag_id -> name
let tagUnits = {};     // tag_id -> unit

const SERIES_PALETTE = [
    "#89b4fa",
    "#a6e3a1",
    "#f9e2af",
    "#f38ba8",
    "#cba6f7",
    "#94e2d5",
];

function getSeriesColor(tagId, index) {
    const paletteColor = SERIES_PALETTE[index % SERIES_PALETTE.length];
    const svgEl = svgHost.querySelector("svg");
    if (svgEl) {
        const displayName = tagNames[tagId];
        if (displayName) {
            const texts = [...svgEl.querySelectorAll("text")];
            const match = texts.find((t) => t.textContent && t.textContent.trim() === displayName);
            if (match) {
                const x = parseFloat(match.getAttribute("x"));
                const y = parseFloat(match.getAttribute("y"));
                const rects = [...svgEl.querySelectorAll("rect")];
                const legRect = rects.find((r) => {
                    const rx = parseFloat(r.getAttribute("x"));
                    const ry = parseFloat(r.getAttribute("y"));
                    return Number.isFinite(rx) && Number.isFinite(ry) &&
                        Math.abs(ry - (y - 4)) < 3 && rx < x && (x - rx) < 40;
                });
                if (legRect && legRect.getAttribute("fill")) {
                    return legRect.getAttribute("fill");
                }
            }
        }
    }
    return paletteColor;
}

function escapeHtml(value) {
    return String(value ?? "")
        .replaceAll("&", "&amp;")
        .replaceAll("<", "&lt;")
        .replaceAll(">", "&gt;")
        .replaceAll('"', "&quot;");
}

function toLocalInputVal(ms) {
    const d = new Date(ms);
    const pad = (n) => String(n).padStart(2, "0");
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

function fromLocalInputVal(val) {
    if (!val) return null;
    const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?$/.exec(val.trim());
    if (!m) {
        const t = Date.parse(val);
        return Number.isNaN(t) ? null : t;
    }
    const d = new Date(
        Number(m[1]),
        Number(m[2]) - 1,
        Number(m[3]),
        Number(m[4]),
        Number(m[5]),
        Number(m[6] || "0"),
        0
    );
    const t = d.getTime();
    return Number.isNaN(t) ? null : t;
}

function fmtShortTime(ms) {
    return new Date(ms).toLocaleTimeString("de-DE", { hour12: false });
}

function valueAtTimestamp(points, ts) {
    if (!Array.isArray(points) || points.length === 0) return "-";
    let chosen = null;
    for (const p of points) {
        if (p.ts <= ts) chosen = p.val;
        else break;
    }
    if (chosen === null) chosen = points[0].val;
    return typeof chosen === "number" ? chosen.toFixed(1).replace(/\.?0+$/, "") : String(chosen);
}

function formatValueWithUnit(rawValStr, unit) {
    if (rawValStr === "-" || !unit) return rawValStr;
    return `${rawValStr} ${unit}`;
}

function updateChartMeta() {
    if (!chartConfig) return;
    const labels = tagIds.map((id) => {
        const base = tagNames[id] ? `${tagNames[id]} (#${id})` : `Tag #${id}`;
        const unit = tagUnits[id];
        return unit ? `${base} [${unit}]` : base;
    });
    document.getElementById("chartMeta").textContent =
        `Chart #${chartConfig.id} · ${labels.join(", ")}`;
}

function clientXToPlotRatio(clientX, metrics) {
    const svgEl = svgHost.querySelector("svg");
    const fallbackRect = svgEl ? svgEl.getBoundingClientRect() : chartStage.getBoundingClientRect();
    const widthPx = Math.max(1, fallbackRect.width);

    let leftPx = fallbackRect.left;
    let plotWidthPx = widthPx;

    if (
        svgEl &&
        Number.isFinite(metrics.minX) &&
        Number.isFinite(metrics.maxX) &&
        metrics.maxX > metrics.minX &&
        metrics.vbWidth > 0
    ) {
        leftPx = fallbackRect.left + (metrics.minX / metrics.vbWidth) * widthPx;
        plotWidthPx = Math.max(1, ((metrics.maxX - metrics.minX) / metrics.vbWidth) * widthPx);
    }

    return Math.min(1, Math.max(0, (clientX - leftPx) / plotWidthPx));
}

function applyRatioFromPointer(r, isStart) {
    if (isStart) {
        ratioStart = Math.min(r, ratioEnd - 0.01);
    } else {
        ratioEnd = Math.max(r, ratioStart + 0.01);
    }
    syncCursorUi();
}

function attachChartBadgeDrag(badgeEl, isStart) {
    let dragging = false;
    badgeEl.addEventListener("pointerdown", (e) => {
        e.preventDefault();
        e.stopPropagation();
        dragging = true;
        badgeEl.setPointerCapture(e.pointerId);
    });
    badgeEl.addEventListener("pointermove", (e) => {
        if (!dragging) return;
        const metrics = getPlotMetrics();
        const r = clientXToPlotRatio(e.clientX, metrics);
        applyRatioFromPointer(r, isStart);
    });
    const stopDrag = (e) => {
        if (!dragging) return;
        dragging = false;
        if (e && e.pointerId !== undefined && badgeEl.hasPointerCapture(e.pointerId)) {
            badgeEl.releasePointerCapture(e.pointerId);
        }
    };
    badgeEl.addEventListener("pointerup", stopDrag);
    badgeEl.addEventListener("pointercancel", stopDrag);
}

function renderLegend(startMomentTs, endMomentTs) {
    legendBox.innerHTML = "";
    tagIds.forEach((id, idx) => {
        const displayName = tagNames[id] || `Tag #${id}`;
        const unit = tagUnits[id] || "";
        const seriesColor = getSeriesColor(id, idx);
        const startValStr = formatValueWithUnit(
            valueAtTimestamp(seriesPoints[id], startMomentTs),
            unit
        );
        const endValStr = formatValueWithUnit(
            valueAtTimestamp(seriesPoints[id], endMomentTs),
            unit
        );
        const card = document.createElement("div");
        card.className = "legend-item";
        card.innerHTML = `
          <div>
            <strong style="color:${escapeHtml(seriesColor)};">${escapeHtml(displayName)}</strong>
            <div class="muted">Tag #${id}${unit ? ` · [${escapeHtml(unit)}]` : ""}</div>
          </div>
          <div class="legend-values">
            <div class="legend-val-box">
              <span class="legend-val-caption" style="color:var(--start-col);">Links</span>
              <span class="legend-val-start">${escapeHtml(startValStr)}</span>
            </div>
            <div class="legend-val-box">
              <span class="legend-val-caption" style="color:var(--end-col);">Rechts</span>
              <span class="legend-val-end">${escapeHtml(endValStr)}</span>
            </div>
          </div>
        `;
        legendBox.appendChild(card);
    });
}

function getPlotMetrics() {
    const svgEl = svgHost.querySelector("svg");
    let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
    let vbWidth = 0, vbHeight = 0, rectHeight = 0;

    if (svgEl) {
        const vb = svgEl.viewBox && svgEl.viewBox.baseVal;
        const rect = svgEl.getBoundingClientRect();
        rectHeight = rect.height;
        const plotLines = [...svgEl.querySelectorAll("line")];
        if (vb && vb.width > 0 && vb.height > 0 && plotLines.length > 0) {
            vbWidth = vb.width;
            vbHeight = vb.height;
            for (const ln of plotLines) {
                const x1 = parseFloat(ln.getAttribute("x1"));
                const x2 = parseFloat(ln.getAttribute("x2"));
                const y1 = parseFloat(ln.getAttribute("y1"));
                const y2 = parseFloat(ln.getAttribute("y2"));
                if (Number.isFinite(x1) && Number.isFinite(x2) && Math.abs(x2 - x1) > 20) {
                    minX = Math.min(minX, x1, x2);
                    maxX = Math.max(maxX, x1, x2);
                }
                if (Number.isFinite(y1) && Number.isFinite(y2)) {
                    minY = Math.min(minY, y1, y2);
                    maxY = Math.max(maxY, y1, y2);
                }
            }
        }
    }

    return { minX, maxX, minY, maxY, vbWidth, vbHeight, rectHeight };
}

function positionSingleCursor(lineEl, badgeEl, ratio, momentMs, metrics) {
    let leftPct = ratio * 100;
    let topPx = 0;
    let bottomPx = 0;

    if (Number.isFinite(metrics.minX) && metrics.maxX > metrics.minX && metrics.vbWidth > 0) {
        const svgX = metrics.minX + ratio * (metrics.maxX - metrics.minX);
        leftPct = (svgX / metrics.vbWidth) * 100;
    }
    if (Number.isFinite(metrics.minY) && metrics.maxY > metrics.minY && metrics.vbHeight > 0) {
        topPx = (metrics.minY / metrics.vbHeight) * metrics.rectHeight;
        bottomPx = Math.max(0, metrics.rectHeight - (metrics.maxY / metrics.vbHeight) * metrics.rectHeight);
    }

    lineEl.style.left = `${leftPct}%`;
    lineEl.style.top = `${topPx}px`;
    lineEl.style.bottom = `${bottomPx}px`;
    badgeEl.textContent = fmtShortTime(momentMs);

    if (leftPct > 82) {
        badgeEl.style.left = "auto";
        badgeEl.style.right = "6px";
    } else {
        badgeEl.style.left = "6px";
        badgeEl.style.right = "auto";
    }
}

function positionCursorOverlays(sMs, eMs) {
    const metrics = getPlotMetrics();
    positionSingleCursor(chartCursorStartLine, chartCursorStartBadge, ratioStart, sMs, metrics);
    positionSingleCursor(chartCursorEndLine, chartCursorEndBadge, ratioEnd, eMs, metrics);
}

function getCursorTimestamps() {
    const span = Math.max(1, windowEndMs - windowStartMs);
    const sMs = Math.round(windowStartMs + ratioStart * span);
    const eMs = Math.round(windowStartMs + ratioEnd * span);
    return { sMs, eMs };
}

function updateZoomButtonsState() {
    const hasSubSelection = ratioEnd - ratioStart < 0.999;
    zoomInBtn.disabled = !hasSubSelection;
    const isZoomedOutFromInitial =
        windowStartMs !== initialStartMs || windowEndMs !== initialEndMs;
    zoomOutBtn.disabled = !isZoomedOutFromInitial;
}

function syncCursorUi() {
    const { sMs, eMs } = getCursorTimestamps();
    updateZoomButtonsState();
    positionCursorOverlays(sMs, eMs);
    renderLegend(sMs, eMs);
}

async function loadTagNames() {
    const plcResp = await fetch("/api/plcs", { credentials: "same-origin" });
    if (!plcResp.ok) return;
    const plcs = await plcResp.json();
    const nameMap = {};
    const unitMap = {};
    for (const plc of plcs) {
        const tResp = await fetch(`/api/plcs/${plc.id}/tags`, { credentials: "same-origin" });
        if (!tResp.ok) continue;
        const tags = await tResp.json();
        for (const t of tags) {
            nameMap[t.id] = t.name;
            unitMap[t.id] = typeof t.unit === "string" ? t.unit.trim() : "";
        }
    }
    tagNames = nameMap;
    tagUnits = unitMap;
    updateChartMeta();
    const { sMs, eMs } = getCursorTimestamps();
    renderLegend(sMs, eMs);
}

async function loadSvgChart(startMs, endMs) {
    if (tagIds.length === 0) return;
    const requestId = ++chartRequestId;
    const q = `/api/tags/history?tag_ids=${encodeURIComponent(tagIds.join(","))}&start_ms=${startMs}&end_ms=${endMs}&format=json`;
    const resp = await fetch(q, { credentials: "same-origin" });
    if (requestId !== chartRequestId) return;
    if (resp.status === 401) {
        window.location.href = "/admin";
        return;
    }
    if (!resp.ok) {
        svgHost.innerHTML = `<div class="muted">SVG konnte nicht geladen werden (${resp.status}).</div>`;
        return;
    }
    const chartData = await resp.json();
    if (requestId !== chartRequestId) return;
    if (typeof chartData.svg !== "string" || !Array.isArray(chartData.series)) {
        svgHost.innerHTML = `<div class="muted">SVG-Antwort ist ungültig.</div>`;
        return;
    }
    seriesPoints = Object.fromEntries(
        chartData.series.map((series) => [series.tag_id, series.points])
    );
    svgHost.innerHTML = chartData.svg;
    syncCursorUi();
}

function applyVisibleWindow(startMs, endMs, isInitialRange = false) {
    if (isInitialRange) {
        initialStartMs = startMs;
        initialEndMs = endMs;
    }
    windowStartMs = startMs;
    windowEndMs = endMs;
    ratioStart = 0.0;
    ratioEnd = 1.0;
    dtStart.value = toLocalInputVal(windowStartMs);
    dtEnd.value = toLocalInputVal(windowEndMs);
    syncCursorUi();
    loadSvgChart(windowStartMs, windowEndMs);
}

function setHoursPreset(hours) {
    const now = Date.now();
    applyVisibleWindow(now - hours * 3600 * 1000, now, true);
}

attachChartBadgeDrag(chartCursorStartBadge, true);
attachChartBadgeDrag(chartCursorEndBadge, false);
window.addEventListener("resize", syncCursorUi);

zoomInBtn?.addEventListener("click", () => {
    const { sMs, eMs } = getCursorTimestamps();
    if (eMs > sMs) {
        applyVisibleWindow(sMs, eMs, false);
    }
});

zoomOutBtn?.addEventListener("click", () => {
    if (initialEndMs > initialStartMs) {
        applyVisibleWindow(initialStartMs, initialEndMs, false);
    }
});

document.getElementById("btn8h").addEventListener("click", () => setHoursPreset(8));
document.getElementById("btn24h").addEventListener("click", () => setHoursPreset(24));
document.getElementById("applyRangeBtn").addEventListener("click", () => {
    const s = fromLocalInputVal(dtStart.value);
    const e = fromLocalInputVal(dtEnd.value);
    if (!s || !e || e <= s) return;
    applyVisibleWindow(s, e, true);
});

(async function init() {
    const resp = await fetch(`/api/charts/${chartId}`, { credentials: "same-origin" });
    if (resp.status === 401) {
        window.location.href = "/admin";
        return;
    }
    if (!resp.ok) {
        document.getElementById("chartTitle").textContent = "Chart nicht gefunden";
        return;
    }
    chartConfig = await resp.json();
    document.getElementById("chartTitle").textContent = chartConfig.title;
    document.title = chartConfig.title + " – Chart";
    try { tagIds = JSON.parse(chartConfig.tag_ids_json) || []; } catch (_) { tagIds = []; }
    updateChartMeta();
    await loadTagNames();
    setHoursPreset(chartConfig.default_range_hours || 8);
})();