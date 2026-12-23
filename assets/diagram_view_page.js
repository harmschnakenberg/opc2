const diagramId = parseInt(window.location.pathname.split("/").filter(Boolean).pop(), 10);
const svgEl = document.getElementById("diagramSvg");
const stageEl = document.getElementById("diagramStage");

const INITIAL_VB = { x: 0, y: 0, w: 1920, h: 1080 };
let viewBox = { ...INITIAL_VB };
let isPanning = false;
let panStart = { x: 0, y: 0 };

let schema = { nodes: [], pipes: [], badges: [] };
let catalogDoc = null;
let liveMap = {};
let tagUnits = {};
let badgeStateMap = {};
const nodeElements = new Map();
const badgeElements = new Map();

function makeSvg(tag, attrs = {}) {
    const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
    for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
    return el;
}

function clientToSvgPoint(evt) {
    const pt = svgEl.createSVGPoint();
    pt.x = evt.clientX;
    pt.y = evt.clientY;
    const ctm = svgEl.getScreenCTM();
    return ctm ? pt.matrixTransform(ctm.inverse()) : { x: 0, y: 0 };
}

function applyViewBox() {
    svgEl.setAttribute("viewBox", `${viewBox.x} ${viewBox.y} ${viewBox.w} ${viewBox.h}`);
}

function zoomAt(factor, cx, cy) {
    const nextW = Math.max(320, Math.min(3840, viewBox.w * factor));
    const ratio = nextW / viewBox.w;
    viewBox.w = nextW;
    viewBox.h = nextW * (INITIAL_VB.h / INITIAL_VB.w);
    viewBox.x = cx - (cx - viewBox.x) * ratio;
    viewBox.y = cy - (cy - viewBox.y) * ratio;
    applyViewBox();
}

function isAllowedStaticLink(href) {
    if (typeof href !== "string") return false;
    const trimmed = href.trim();
    return /^\/(chart|setpoint|dashboard)(\/\d+)?$/.test(trimmed);
}

function collectBoundTagIds() {
    const ids = new Set();
    const collectFromAnim = (anim) => {
        if (!anim) return;
        for (const key of ["fill", "line", "visible", "blink", "level", "value"]) {
            const tid = anim[key]?.tag_id;
            if (tid) ids.add(Number(tid));
        }
    };
    for (const n of schema.nodes || []) collectFromAnim(n.animations);
    for (const b of schema.badges || []) {
        if (b.tag_id) ids.add(Number(b.tag_id));
        collectFromAnim(b.animations);
    }
    return [...ids];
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

function buildSceneOnce() {
    svgEl.innerHTML = "";
    nodeElements.clear();
    badgeElements.clear();

    // Statische Rohrleitungen
    for (const pipe of schema.pipes || []) {
        if (!Array.isArray(pipe.points) || pipe.points.length < 2) continue;
        const d = pipe.points.map((p, i) => `${i === 0 ? "M" : "L"} ${p.x} ${p.y}`).join(" ");
        svgEl.appendChild(makeSvg("path", {
            d,
            fill: "none",
            stroke: "#94a3b8",
            "stroke-width": 4,
            "stroke-linejoin": "round",
        }));
    }

    // Symbole
    for (const node of schema.nodes || []) {
        const g = makeSvg("g", {
            transform: `translate(${node.x}, ${node.y}) rotate(${node.rotate || 0})`,
        });
        const tpl = catalogDoc?.getElementById(node.symbol_id);
        if (tpl) {
            const clone = document.importNode(tpl, true);
            clone.removeAttribute("id");
            g.appendChild(clone);
        }
        if (isAllowedStaticLink(node.link)) {
            g.classList.add("diagram-link");
            g.addEventListener("click", (e) => {
                if (isPanning) return;
                e.stopPropagation();
                window.location.href = node.link.trim();
            });
        }
        svgEl.appendChild(g);
        nodeElements.set(node.id, g);
    }

    // Eigenständige Alarm-Badges
    for (const badge of schema.badges || []) {
        const g = makeSvg("g", {
            transform: `translate(${badge.x}, ${badge.y}) rotate(${badge.rotate || 0})`,
        });
        const tpl = catalogDoc?.getElementById("sym-alarm-badge");
        if (tpl) {
            const clone = document.importNode(tpl, true);
            clone.removeAttribute("id");
            g.appendChild(clone);
        }
        if (isAllowedStaticLink(badge.link)) {
            g.classList.add("diagram-link");
            g.addEventListener("click", (e) => {
                if (isPanning) return;
                e.stopPropagation();
                window.location.href = badge.link.trim();
            });
        }
        svgEl.appendChild(g);
        badgeElements.set(badge.id, g);
    }
}

function applyAllAnimations() {
    for (const node of schema.nodes || []) {
        const g = nodeElements.get(node.id);
        if (g) window.DiagramRuntime.applyItemAnimations(g, node, liveMap, tagUnits, badgeStateMap, false);
    }
    for (const badge of schema.badges || []) {
        const g = badgeElements.get(badge.id);
        if (g) window.DiagramRuntime.applyItemAnimations(g, badge, liveMap, tagUnits, badgeStateMap, true);
    }
}

async function pollLiveAndBadges() {
    const tagIds = collectBoundTagIds();
    if (tagIds.length === 0) return;

    const idsParam = encodeURIComponent(tagIds.join(","));
    const [liveResp, badgeResp] = await Promise.all([
        fetch(`/api/live-values?tag_ids=${idsParam}`, { credentials: "same-origin" }),
        fetch(`/api/diagrams/${diagramId}/alarm-badges?tag_ids=${idsParam}`, { credentials: "same-origin" }),
    ]);

    if (liveResp.ok) {
        const list = await liveResp.json();
        for (const item of list) liveMap[item.tag_id] = item;
    }
    if (badgeResp.ok) {
        const data = await badgeResp.json();
        const nextMap = {};
        for (const b of data.badges || []) nextMap[b.tag_id] = b.state;
        badgeStateMap = nextMap;
    }
    applyAllAnimations();
}

function bindControls() {
    document.getElementById("zoomInBtn").addEventListener("click", () => {
        zoomAt(0.8, viewBox.x + viewBox.w / 2, viewBox.y + viewBox.h / 2);
    });
    document.getElementById("zoomOutBtn").addEventListener("click", () => {
        zoomAt(1.25, viewBox.x + viewBox.w / 2, viewBox.y + viewBox.h / 2);
    });
    document.getElementById("resetViewBtn").addEventListener("click", () => {
        viewBox = { ...INITIAL_VB };
        applyViewBox();
    });
    document.getElementById("fullscreenBtn").addEventListener("click", () => {
        if (!document.fullscreenElement) stageEl.requestFullscreen?.().catch(() => { });
        else document.exitFullscreen?.().catch(() => { });
    });

    svgEl.addEventListener("wheel", (e) => {
        e.preventDefault();
        const pt = clientToSvgPoint(e);
        zoomAt(e.deltaY > 0 ? 1.15 : 0.85, pt.x, pt.y);
    }, { passive: false });

    svgEl.addEventListener("pointerdown", (e) => {
        if (e.button !== 0) return;
        isPanning = true;
        panStart = clientToSvgPoint(e);
        svgEl.classList.add("panning");
        svgEl.setPointerCapture(e.pointerId);
    });

    svgEl.addEventListener("pointermove", (e) => {
        if (!isPanning) return;
        const cur = clientToSvgPoint(e);
        viewBox.x += panStart.x - cur.x;
        viewBox.y += panStart.y - cur.y;
        applyViewBox();
    });

    const stopPan = () => {
        isPanning = false;
        svgEl.classList.remove("panning");
    };
    svgEl.addEventListener("pointerup", stopPan);
    svgEl.addEventListener("pointercancel", stopPan);
}

(async function init() {
    bindControls();

    const [svgResp, diagResp] = await Promise.all([
        fetch("/assets/magazin.svg", { credentials: "same-origin" }),
        fetch(`/api/diagrams/${diagramId}`, { credentials: "same-origin" }),
    ]);

    if (diagResp.status === 401) {
        window.location.href = "/admin";
        return;
    }
    if (!diagResp.ok) {
        document.getElementById("diagramTitle").textContent = "Schema nicht gefunden";
        return;
    }

    const svgText = await svgResp.text();
    catalogDoc = new DOMParser().parseFromString(svgText, "image/svg+xml");

    const cfg = await diagResp.json();
    document.getElementById("diagramTitle").textContent = cfg.title;
    document.title = `${cfg.title} – Schema`;
    document.getElementById("diagramSub").textContent = `Schema #${cfg.id} · 1920×1080`;

    try {
        const parsed = JSON.parse(cfg.schema_json || "{}");
        schema = {
            nodes: Array.isArray(parsed.nodes) ? parsed.nodes : [],
            pipes: Array.isArray(parsed.pipes) ? parsed.pipes : [],
            badges: Array.isArray(parsed.badges) ? parsed.badges : [],
        };
    } catch (_) {
        schema = { nodes: [], pipes: [], badges: [] };
    }

    await loadTagUnits();
    buildSceneOnce();
    await pollLiveAndBadges();
    setInterval(pollLiveAndBadges, 1000);
})();