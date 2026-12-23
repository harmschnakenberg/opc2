const GRID = 10;
const VB_W = 1920;
const VB_H = 1080;
const COLS = VB_W / GRID;
const ROWS = VB_H / GRID;

const editorSvg = document.getElementById("editorSvg");
const symbolSelect = document.getElementById("symbolSelect");
const diagramsBody = document.getElementById("diagramsBody");
const inspectorEmpty = document.getElementById("inspectorEmpty");
const inspectorPanel = document.getElementById("inspectorPanel");

let catalogDefs = null;
let allTags = [];
let tagMap = {};
let connectMode = false;
let pendingSourceNodeId = null;
let selectedRef = null; // { kind: "node" | "badge" | "pipe", id: string }
let dragState = null;

const nodeDomMap = new Map();
const badgeDomMap = new Map();
const pipeDomMap = new Map();

let schemaState = {
    viewport: { width: VB_W, height: VB_H, grid_size: GRID },
    nodes: [],
    pipes: [],
    badges: [],
};

function snap(v) {
    return Math.round(Number(v || 0) / GRID) * GRID;
}

function uid(prefix) {
    return `${prefix}_${Math.random().toString(36).slice(2, 8)}`;
}

function getNodeById(id) {
    return schemaState.nodes.find((n) => n.id === id) || null;
}

function getBadgeById(id) {
    return schemaState.badges.find((b) => b.id === id) || null;
}

function getPipeById(id) {
    return schemaState.pipes.find((p) => p.id === id) || null;
}

function sanitizePipesAgainstNodes() {
    const validNodeIds = new Set(schemaState.nodes.map((n) => n.id));
    schemaState.pipes = (schemaState.pipes || []).filter(
        (p) => validNodeIds.has(p.from_node_id) && validNodeIds.has(p.to_node_id)
    );
}

function rotatedPorts(node) {
    if (!node) return [];
    const def = catalogDefs?.symbols?.[node.symbol_id];
    if (!def || !Array.isArray(def.ports)) return [];
    const rot = ((Number(node.rotate || 0) % 360) + 360) % 360;
    const rad = (rot * Math.PI) / 180;
    const cos = Math.cos(rad);
    const sin = Math.sin(rad);
    const dirs = ["N", "E", "S", "W"];
    const shift = rot / 90;
    return def.ports.map((p) => {
        const rx = p.x * cos - p.y * sin;
        const ry = p.x * sin + p.y * cos;
        const idx = dirs.indexOf(p.dir);
        return {
            id: p.id,
            x: snap(node.x + rx),
            y: snap(node.y + ry),
            dir: idx >= 0 ? dirs[(idx + shift) % 4] : p.dir,
        };
    });
}

function buildObstacleGrid(ignoreNodeIds = new Set()) {
    const blocked = new Uint8Array(COLS * ROWS);
    const pad = 2; // 20px Puffer um Symbole
    for (const n of schemaState.nodes) {
        if (ignoreNodeIds.has(n.id)) continue;
        const def = catalogDefs?.symbols?.[n.symbol_id] || { width: 50, height: 50 };
        const hw = Math.ceil(def.width / 2 / GRID) + pad;
        const hh = Math.ceil(def.height / 2 / GRID) + pad;
        const cx = Math.round(n.x / GRID);
        const cy = Math.round(n.y / GRID);
        for (let gy = Math.max(0, cy - hh); gy <= Math.min(ROWS - 1, cy + hh); gy++) {
            for (let gx = Math.max(0, cx - hw); gx <= Math.min(COLS - 1, cx + hw); gx++) {
                blocked[gy * COLS + gx] = 1;
            }
        }
    }
    return blocked;
}

// A* orthogonal routing mit Turn-Penalty
function routeOrthogonal(startPt, endPt, blocked) {
    const sx = Math.max(0, Math.min(COLS - 1, Math.round(startPt.x / GRID)));
    const sy = Math.max(0, Math.min(ROWS - 1, Math.round(startPt.y / GRID)));
    const tx = Math.max(0, Math.min(COLS - 1, Math.round(endPt.x / GRID)));
    const ty = Math.max(0, Math.min(ROWS - 1, Math.round(endPt.y / GRID)));

    const dirs = [
        [1, 0],
        [-1, 0],
        [0, 1],
        [0, -1],
    ];
    const startKey = `${sx},${sy},-1`;
    const open = [{ x: sx, y: sy, dir: -1, g: 0, f: Math.abs(tx - sx) + Math.abs(ty - sy), key: startKey }];
    const cameFrom = new Map();
    const gScore = new Map([[startKey, 0]]);
    const closed = new Set();

    while (open.length > 0) {
        open.sort((a, b) => a.f - b.f);
        const cur = open.shift();
        if (cur.x === tx && cur.y === ty) {
            const pts = [];
            let k = cur.key;
            while (k) {
                const [px, py] = k.split(",").map(Number);
                pts.push({ x: px * GRID, y: py * GRID });
                k = cameFrom.get(k);
            }
            pts.reverse();
            return compressCollinear(pts);
        }
        if (closed.has(cur.key)) continue;
        closed.add(cur.key);

        for (let d = 0; d < 4; d++) {
            const nx = cur.x + dirs[d][0];
            const ny = cur.y + dirs[d][1];
            if (nx < 0 || ny < 0 || nx >= COLS || ny >= ROWS) continue;
            const isTarget = nx === tx && ny === ty;
            if (!isTarget && blocked[ny * COLS + nx]) continue;

            const turnPenalty = cur.dir !== -1 && cur.dir !== d ? 3 : 0;
            const ng = cur.g + 1 + turnPenalty;
            const nkey = `${nx},${ny},${d}`;
            if (ng < (gScore.get(nkey) ?? Infinity)) {
                gScore.set(nkey, ng);
                cameFrom.set(nkey, cur.key);
                const h = Math.abs(tx - nx) + Math.abs(ty - ny);
                open.push({ x: nx, y: ny, dir: d, g: ng, f: ng + h, key: nkey });
            }
        }
    }
    return compressCollinear([
        { x: sx * GRID, y: sy * GRID },
        { x: sx * GRID, y: ty * GRID },
        { x: tx * GRID, y: ty * GRID },
    ]);
}

function compressCollinear(pts) {
    if (pts.length <= 2) return pts;
    const out = [pts[0]];
    for (let i = 1; i < pts.length - 1; i++) {
        const prev = out[out.length - 1];
        const cur = pts[i];
        const next = pts[i + 1];
        const sameX = prev.x === cur.x && cur.x === next.x;
        const sameY = prev.y === cur.y && cur.y === next.y;
        if (!sameX && !sameY) out.push(cur);
    }
    out.push(pts[pts.length - 1]);
    return out;
}

function reroutePipesForNodes(nodeIdSet = null) {
    sanitizePipesAgainstNodes();
    const blocked = buildObstacleGrid(new Set());
    for (const pipe of schemaState.pipes) {
        if (nodeIdSet && !nodeIdSet.has(pipe.from_node_id) && !nodeIdSet.has(pipe.to_node_id)) {
            continue;
        }
        const fromNode = getNodeById(pipe.from_node_id);
        const toNode = getNodeById(pipe.to_node_id);
        if (!fromNode || !toNode) continue;
        const fp = rotatedPorts(fromNode);
        const tp = rotatedPorts(toNode);
        const pStart = fp.find((p) => p.id === pipe.from_port) || fp[0] || { x: fromNode.x, y: fromNode.y };
        const pEnd = tp.find((p) => p.id === pipe.to_port) || tp[0] || { x: toNode.x, y: toNode.y };
        pipe.points = routeOrthogonal(pStart, pEnd, blocked);
    }
}

function pipePointsToPathD(points) {
    if (!Array.isArray(points) || points.length < 2) return "";
    return points.map((p, i) => `${i === 0 ? "M" : "L"} ${p.x} ${p.y}`).join(" ");
}

function updatePipePathsInDom(nodeIdSet = null) {
    for (const pipe of schemaState.pipes) {
        if (nodeIdSet && !nodeIdSet.has(pipe.from_node_id) && !nodeIdSet.has(pipe.to_node_id)) {
            continue;
        }
        const pair = pipeDomMap.get(pipe.id);
        if (!pair) continue;
        const d = pipePointsToPathD(pipe.points);
        pair.hitPath.setAttribute("d", d);
        pair.visiblePath.setAttribute("d", d);
    }
}

function svgEl(tag, attrs = {}) {
    const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
    for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
    return el;
}

function clientToSvg(evt) {
    const pt = editorSvg.createSVGPoint();
    pt.x = evt.clientX;
    pt.y = evt.clientY;
    const m = editorSvg.getScreenCTM();
    return m ? pt.matrixTransform(m.inverse()) : { x: 0, y: 0 };
}

function renderCanvas() {
    sanitizePipesAgainstNodes();
    editorSvg.innerHTML = "";
    nodeDomMap.clear();
    badgeDomMap.clear();
    pipeDomMap.clear();

    const defs = svgEl("defs");
    const gridPat = svgEl("pattern", { id: "grid10", width: GRID, height: GRID, patternUnits: "userSpaceOnUse" });
    gridPat.appendChild(svgEl("path", {
        d: `M ${GRID} 0 L 0 0 0 ${GRID}`,
        fill: "none",
        stroke: "rgba(148,163,184,0.12)",
        "stroke-width": 1,
    }));
    defs.appendChild(gridPat);
    editorSvg.appendChild(defs);
    editorSvg.appendChild(svgEl("rect", { x: 0, y: 0, width: VB_W, height: VB_H, fill: "url(#grid10)" }));

    // Rohre (inkl. Hit-Path & Auswahl-Hervorhebung)
    for (const pipe of schemaState.pipes) {
        const d = pipePointsToPathD(pipe.points);
        if (!d) continue;
        const isSelected = selectedRef?.kind === "pipe" && selectedRef.id === pipe.id;

        const hitPath = svgEl("path", {
            d,
            fill: "none",
            stroke: "transparent",
            "stroke-width": 16,
            style: "cursor:pointer;",
        });
        hitPath.addEventListener("pointerdown", (e) => {
            e.stopPropagation();
            selectedRef = { kind: "pipe", id: pipe.id };
            syncInspectorFromSelection();
            renderCanvas();
        });
        editorSvg.appendChild(hitPath);

        const visiblePath = svgEl("path", {
            d,
            fill: "none",
            stroke: isSelected ? "#f59e0b" : "#94a3b8",
            "stroke-width": isSelected ? 6 : 4,
            "stroke-linejoin": "round",
            "pointer-events": "none",
        });
        editorSvg.appendChild(visiblePath);
        pipeDomMap.set(pipe.id, { hitPath, visiblePath });
    }

    const tplRoot = catalogDefs?.svgDoc;

    // Symbole
    for (const node of schemaState.nodes) {
        const g = svgEl("g", {
            transform: `translate(${node.x}, ${node.y}) rotate(${node.rotate || 0})`,
            style: "cursor:grab;",
        });
        const tpl = tplRoot?.getElementById(node.symbol_id);
        if (tpl) {
            const clone = document.importNode(tpl, true);
            clone.removeAttribute("id");
            const unit = node.animations?.value?.tag_id ? (tagMap[node.animations.value.tag_id]?.unit || "") : "";
            const unitEl = clone.querySelector(".unit");
            if (unitEl && unit) unitEl.textContent = unit;
            g.appendChild(clone);
        }
        if (selectedRef?.kind === "node" && selectedRef.id === node.id) {
            const def = catalogDefs?.symbols?.[node.symbol_id] || { width: 50, height: 50 };
            g.appendChild(svgEl("rect", {
                x: -def.width / 2 - 4,
                y: -def.height / 2 - 4,
                width: def.width + 8,
                height: def.height + 8,
                fill: "none",
                stroke: "#38bdf8",
                "stroke-width": 2,
                "stroke-dasharray": "6 3",
            }));
        }
        g.addEventListener("pointerdown", (e) => onItemPointerDown(e, "node", node.id));
        editorSvg.appendChild(g);
        nodeDomMap.set(node.id, g);
    }

    // Eigenständige Alarm-Badges
    for (const badge of schemaState.badges) {
        const g = svgEl("g", {
            transform: `translate(${badge.x}, ${badge.y})`,
            style: "cursor:grab;",
        });
        const tpl = tplRoot?.getElementById("sym-alarm-badge");
        if (tpl) {
            const clone = document.importNode(tpl, true);
            clone.removeAttribute("id");
            g.appendChild(clone);
        }
        if (selectedRef?.kind === "badge" && selectedRef.id === badge.id) {
            g.appendChild(svgEl("rect", {
                x: -16,
                y: -16,
                width: 32,
                height: 32,
                fill: "none",
                stroke: "#f59e0b",
                "stroke-width": 2,
            }));
        }
        g.addEventListener("pointerdown", (e) => onItemPointerDown(e, "badge", badge.id));
        editorSvg.appendChild(g);
        badgeDomMap.set(badge.id, g);
    }
}

function deleteSelectedItem() {
    if (!selectedRef) return;

    if (selectedRef.kind === "node") {
        schemaState.nodes = schemaState.nodes.filter((n) => n.id !== selectedRef.id);
        schemaState.pipes = schemaState.pipes.filter(
            (p) => p.from_node_id !== selectedRef.id && p.to_node_id !== selectedRef.id
        );
        if (pendingSourceNodeId === selectedRef.id) pendingSourceNodeId = null;
        showStatus("Symbol und zugehörige Rohrleitungen gelöscht.");
    } else if (selectedRef.kind === "badge") {
        schemaState.badges = schemaState.badges.filter((b) => b.id !== selectedRef.id);
        showStatus("Alarm-Badge gelöscht.");
    } else if (selectedRef.kind === "pipe") {
        schemaState.pipes = schemaState.pipes.filter((p) => p.id !== selectedRef.id);
        showStatus("Rohrleitung gelöscht.");
    }

    selectedRef = null;
    dragState = null;
    syncInspectorFromSelection();
    renderCanvas();
}

document.getElementById("deleteSelectedBtn").addEventListener("click", deleteSelectedItem);

function onItemPointerDown(e, kind, id) {
    if (e.button !== 0) return;
    e.stopPropagation();

    if (kind === "node" && connectMode) {
        if (!pendingSourceNodeId) {
            pendingSourceNodeId = id;
            showStatus(`Start-Symbol ${id} gewählt – Ziel-Symbol anklicken.`);
            return;
        }
        if (pendingSourceNodeId !== id) {
            const src = getNodeById(pendingSourceNodeId);
            const dst = getNodeById(id);
            if (!src || !dst) {
                pendingSourceNodeId = null;
                showStatus("Verbindung abgebrochen: Quell- oder Ziel-Symbol fehlt.", true);
                return;
            }
            const sp = rotatedPorts(src)[0] || { id: "default" };
            const dp = rotatedPorts(dst)[0] || { id: "default" };
            schemaState.pipes.push({
                id: uid("pipe"),
                from_node_id: src.id,
                from_port: sp.id,
                to_node_id: dst.id,
                to_port: dp.id,
                points: [],
            });
            reroutePipesForNodes(new Set([src.id, dst.id]));
            renderCanvas();
            showStatus("Rohrleitung automatisch geroutet.");
        }
        pendingSourceNodeId = null;
        return;
    }

    const item = kind === "node" ? getNodeById(id) : getBadgeById(id);
    if (!item) return;

    const selectionChanged = !selectedRef || selectedRef.kind !== kind || selectedRef.id !== id;
    selectedRef = { kind, id };
    syncInspectorFromSelection();
    if (selectionChanged) {
        renderCanvas();
    }

    const startPt = clientToSvg(e);
    dragState = {
        kind,
        id,
        pointerId: e.pointerId,
        offsetX: startPt.x - item.x,
        offsetY: startPt.y - item.y,
        moved: false,
    };

    try {
        editorSvg.setPointerCapture(e.pointerId);
    } catch (_) { }
}

editorSvg.addEventListener("pointermove", (e) => {
    if (!dragState || e.pointerId !== dragState.pointerId) return;
    const pt = clientToSvg(e);
    const item = dragState.kind === "node" ? getNodeById(dragState.id) : getBadgeById(dragState.id);
    if (!item) return;

    const nx = Math.max(0, Math.min(VB_W, snap(pt.x - dragState.offsetX)));
    const ny = Math.max(0, Math.min(VB_H, snap(pt.y - dragState.offsetY)));
    if (nx === item.x && ny === item.y) return;

    item.x = nx;
    item.y = ny;
    dragState.moved = true;

    const g = dragState.kind === "node" ? nodeDomMap.get(item.id) : badgeDomMap.get(item.id);
    if (g) {
        const rot = dragState.kind === "node" ? ` rotate(${item.rotate || 0})` : "";
        g.setAttribute("transform", `translate(${item.x}, ${item.y})${rot}`);
    }
    if (dragState.kind === "node") {
        reroutePipesForNodes(new Set([item.id]));
        updatePipePathsInDom(new Set([item.id]));
    }
    syncInspectorFromSelection();
});

function finishDrag(e) {
    if (!dragState) return;
    if (e && dragState.pointerId !== undefined && e.pointerId !== dragState.pointerId) return;
    const wasMoved = dragState.moved;
    try {
        editorSvg.releasePointerCapture(dragState.pointerId);
    } catch (_) { }
    dragState = null;
    if (wasMoved) {
        renderCanvas();
    }
}

editorSvg.addEventListener("pointerup", finishDrag);
editorSvg.addEventListener("pointercancel", finishDrag);

function populateTagSelects() {
    const selects = [
        document.getElementById("animFillTag"),
        document.getElementById("animLineTag"),
        document.getElementById("animVisTag"),
        document.getElementById("animBlinkTag"),
        document.getElementById("animLevelTag"),
        document.getElementById("animValueTag"),
    ];
    for (const sel of selects) {
        sel.innerHTML = `<option value="">-- kein Tag --</option>`;
        for (const t of allTags) {
            const opt = document.createElement("option");
            opt.value = String(t.id);
            opt.textContent = `${t.name} (#${t.id})`;
            sel.appendChild(opt);
        }
    }
}

function syncInspectorFromSelection() {
    if (selectedRef?.kind === "pipe" && getPipeById(selectedRef.id)) {
        inspectorPanel.classList.add("hidden");
        inspectorEmpty.classList.remove("hidden");
        inspectorEmpty.textContent = "Rohrleitung ausgewählt – über „Auswahl löschen“ oder Entf entfernen.";
        return;
    }

    const item = selectedRef?.kind === "node"
        ? getNodeById(selectedRef.id)
        : selectedRef?.kind === "badge"
            ? getBadgeById(selectedRef.id)
            : null;
    if (!item) {
        inspectorPanel.classList.add("hidden");
        inspectorEmpty.classList.remove("hidden");
        inspectorEmpty.textContent = "Wähle ein Symbol, ein Alarm-Badge oder eine Rohrleitung im Canvas aus.";
        return;
    }
    inspectorEmpty.classList.add("hidden");
    inspectorPanel.classList.remove("hidden");

    document.getElementById("propX").value = item.x;
    document.getElementById("propY").value = item.y;
    document.getElementById("propRotate").value = String(item.rotate || 0);
    document.getElementById("propLink").value = item.link || "";

    const anim = item.animations || {};
    document.getElementById("animFillEnabled").checked = Boolean(anim.fill?.enabled);
    document.getElementById("animFillTag").value = anim.fill?.tag_id ? String(anim.fill.tag_id) : "";
    document.getElementById("animFillExpr").value = anim.fill?.expr || "";
    document.getElementById("animFillTrueColor").value = anim.fill?.true_color || "#22c55e";
    document.getElementById("animFillFalseColor").value = anim.fill?.false_color || "#64748b";

    document.getElementById("animLineEnabled").checked = Boolean(anim.line?.enabled);
    document.getElementById("animLineTag").value = anim.line?.tag_id ? String(anim.line.tag_id) : "";
    document.getElementById("animLineExpr").value = anim.line?.expr || "";
    document.getElementById("animLineTrueColor").value = anim.line?.true_color || "#38bdf8";
    document.getElementById("animLineFalseColor").value = anim.line?.false_color || "#94a3b8";

    document.getElementById("animVisEnabled").checked = Boolean(anim.visible?.enabled);
    document.getElementById("animVisTag").value = anim.visible?.tag_id ? String(anim.visible.tag_id) : "";
    document.getElementById("animVisExpr").value = anim.visible?.expr || "";

    document.getElementById("animBlinkEnabled").checked = Boolean(anim.blink?.enabled);
    document.getElementById("animBlinkTag").value = anim.blink?.tag_id ? String(anim.blink.tag_id) : "";
    document.getElementById("animBlinkExpr").value = anim.blink?.expr || "";

    document.getElementById("animLevelEnabled").checked = Boolean(anim.level?.enabled);
    document.getElementById("animLevelTag").value = anim.level?.tag_id ? String(anim.level.tag_id) : "";

    document.getElementById("animValueEnabled").checked = Boolean(anim.value?.enabled);
    document.getElementById("animValueTag").value = anim.value?.tag_id ? String(anim.value.tag_id) : "";
}

document.getElementById("applyInspectorBtn").addEventListener("click", () => {
    const item = selectedRef?.kind === "node"
        ? getNodeById(selectedRef.id)
        : selectedRef?.kind === "badge"
            ? getBadgeById(selectedRef.id)
            : null;
    if (!item) return;

    item.x = snap(document.getElementById("propX").value);
    item.y = snap(document.getElementById("propY").value);
    item.rotate = Number(document.getElementById("propRotate").value || 0);
    item.link = document.getElementById("propLink").value.trim();

    item.animations = {
        fill: {
            enabled: document.getElementById("animFillEnabled").checked,
            tag_id: Number(document.getElementById("animFillTag").value || 0) || null,
            expr: document.getElementById("animFillExpr").value.trim(),
            true_color: document.getElementById("animFillTrueColor").value,
            false_color: document.getElementById("animFillFalseColor").value,
        },
        line: {
            enabled: document.getElementById("animLineEnabled").checked,
            tag_id: Number(document.getElementById("animLineTag").value || 0) || null,
            expr: document.getElementById("animLineExpr").value.trim(),
            true_color: document.getElementById("animLineTrueColor").value,
            false_color: document.getElementById("animLineFalseColor").value,
        },
        visible: {
            enabled: document.getElementById("animVisEnabled").checked,
            tag_id: Number(document.getElementById("animVisTag").value || 0) || null,
            expr: document.getElementById("animVisExpr").value.trim(),
        },
        blink: {
            enabled: document.getElementById("animBlinkEnabled").checked,
            tag_id: Number(document.getElementById("animBlinkTag").value || 0) || null,
            expr: document.getElementById("animBlinkExpr").value.trim(),
        },
        level: {
            enabled: document.getElementById("animLevelEnabled").checked,
            tag_id: Number(document.getElementById("animLevelTag").value || 0) || null,
        },
        value: {
            enabled: document.getElementById("animValueEnabled").checked,
            tag_id: Number(document.getElementById("animValueTag").value || 0) || null,
        },
    };

    if (selectedRef.kind === "node") {
        reroutePipesForNodes(new Set([item.id]));
    }
    renderCanvas();
    showStatus("Eigenschaften übernommen.");
});

document.getElementById("addSymbolBtn").addEventListener("click", () => {
    const symbolId = symbolSelect.value;
    const node = {
        id: uid("node"),
        symbol_id: symbolId,
        x: 300,
        y: 300,
        rotate: 0,
        link: "",
        animations: {},
    };
    schemaState.nodes.push(node);
    selectedRef = { kind: "node", id: node.id };
    syncInspectorFromSelection();
    renderCanvas();
});

document.getElementById("addBadgeBtn").addEventListener("click", () => {
    const badge = {
        id: uid("badge"),
        x: 420,
        y: 260,
        rotate: 0,
        link: "",
        animations: { blink: { enabled: true, tag_id: null, expr: "" } },
    };
    schemaState.badges.push(badge);
    selectedRef = { kind: "badge", id: badge.id };
    syncInspectorFromSelection();
    renderCanvas();
});

document.getElementById("toggleConnectBtn").addEventListener("click", (e) => {
    connectMode = !connectMode;
    pendingSourceNodeId = null;
    e.target.textContent = `Rohr verbinden: ${connectMode ? "AN" : "AUS"}`;
});

document.getElementById("rotateSelectedBtn").addEventListener("click", () => {
    if (selectedRef?.kind !== "node") return;
    const node = getNodeById(selectedRef.id);
    if (!node) return;
    node.rotate = ((Number(node.rotate || 0) + 90) % 360);
    reroutePipesForNodes(new Set([node.id]));
    syncInspectorFromSelection();
    renderCanvas();
});

document.getElementById("rerouteAllBtn").addEventListener("click", () => {
    reroutePipesForNodes(null);
    renderCanvas();
    showStatus("Alle Rohre neu geroutet.");
});

document.getElementById("saveDiagramBtn").addEventListener("click", async () => {
    clearStatus();
    const title = document.getElementById("diagramTitle").value.trim();
    if (!title) {
        showStatus("Bitte einen Titel angeben.", true);
        return;
    }
    const id = document.getElementById("editDiagramId").value;
    const payload = { title, schema_json: schemaState };
    const resp = id
        ? await apiFetch(`/api/diagrams/${id}`, { method: "PUT", body: JSON.stringify(payload) })
        : await apiFetch("/api/diagrams", { method: "POST", body: JSON.stringify(payload) });
    if (resp.ok) {
        showStatus("Schema gespeichert.");
        await loadDiagrams();
    } else {
        showStatus((await resp.text()) || "Speichern fehlgeschlagen.", true);
    }
});

async function loadDiagrams() {
    const resp = await apiFetch("/api/diagrams");
    if (!resp.ok) return;
    const list = await resp.json();
    diagramsBody.innerHTML = "";
    for (const d of list) {
        const tr = document.createElement("tr");
        tr.innerHTML = `
          <td>${d.id}</td>
          <td>${escapeHtml(d.title)}</td>
          <td><a href="/diagram/${d.id}"><code>/diagram/${d.id}</code></a></td>
          <td class="actions">
            <button class="secondary small" type="button" data-edit="${d.id}">Bearbeiten</button>
            <button class="danger" type="button" data-del="${d.id}">Löschen</button>
          </td>
        `;
        tr.querySelector("[data-edit]").addEventListener("click", async () => {
            const detailResp = await apiFetch(`/api/diagrams/${d.id}`);
            if (!detailResp.ok) return;
            const det = await detailResp.json();
            document.getElementById("editDiagramId").value = String(det.id);
            document.getElementById("diagramTitle").value = det.title;
            document.getElementById("diagramFormTitle").textContent = `Schema #${det.id} bearbeiten`;
            const parsed = JSON.parse(det.schema_json || "{}");
            schemaState = {
                viewport: parsed.viewport || { width: VB_W, height: VB_H, grid_size: GRID },
                nodes: Array.isArray(parsed.nodes) ? parsed.nodes : [],
                pipes: Array.isArray(parsed.pipes) ? parsed.pipes : [],
                badges: Array.isArray(parsed.badges) ? parsed.badges : [],
            };
            sanitizePipesAgainstNodes();
            selectedRef = null;
            dragState = null;
            pendingSourceNodeId = null;
            syncInspectorFromSelection();
            renderCanvas();
        });
        tr.querySelector("[data-del]").addEventListener("click", async () => {
            if (!confirm(`Schema '${d.title}' löschen?`)) return;
            const delResp = await apiFetch(`/api/diagrams/${d.id}`, { method: "DELETE" });
            if (delResp.status === 204) {
                showStatus("Schema gelöscht.");
                await loadDiagrams();
            }
        });
        diagramsBody.appendChild(tr);
    }
}

async function loadTags() {
    const plcResp = await apiFetch("/api/plcs");
    if (!plcResp.ok) return;
    const plcs = await plcResp.json();
    const collected = [];
    for (const plc of plcs) {
        const tResp = await apiFetch(`/api/plcs/${plc.id}/tags`);
        if (!tResp.ok) continue;
        const tags = await tResp.json();
        for (const t of tags) {
            collected.push(t);
            tagMap[t.id] = t;
        }
    }
    allTags = collected;
    populateTagSelects();
}

async function loadCatalogSvg() {
    const resp = await fetch("/assets/magazin.svg", { credentials: "same-origin" });
    const txt = await resp.text();
    const doc = new DOMParser().parseFromString(txt, "image/svg+xml");
    catalogDefs = { symbols: window.DIAGRAM_CATALOG.symbols, svgDoc: doc };
    symbolSelect.innerHTML = "";
    for (const [id, def] of Object.entries(window.DIAGRAM_CATALOG.symbols)) {
        const opt = document.createElement("option");
        opt.value = id;
        opt.textContent = `${def.label} (${id})`;
        symbolSelect.appendChild(opt);
    }
}

document.getElementById("newDiagramBtn").addEventListener("click", () => {
    document.getElementById("editDiagramId").value = "";
    document.getElementById("diagramTitle").value = "";
    document.getElementById("diagramFormTitle").textContent = "Neues R&I-Schema anlegen";
    schemaState = { viewport: { width: VB_W, height: VB_H, grid_size: GRID }, nodes: [], pipes: [], badges: [] };
    selectedRef = null;
    dragState = null;
    pendingSourceNodeId = null;
    syncInspectorFromSelection();
    renderCanvas();
});

document.getElementById("refreshDiagramsBtn").addEventListener("click", loadDiagrams);

async function onAuthenticated() {
    const isAdmin = window.currentUserRole === "admin";
    document.getElementById("saveDiagramBtn").disabled = !isAdmin;
    document.getElementById("deleteSelectedBtn").disabled = !isAdmin;
    await loadCatalogSvg();
    await loadTags();
    renderCanvas();
    await loadDiagrams();
}

window.addEventListener("keydown", (e) => {
    if (e.key !== "Delete" && e.key !== "Backspace") return;
    if (window.currentUserRole !== "admin") return;
    const tag = document.activeElement?.tagName;
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
    if (!selectedRef) return;
    e.preventDefault();
    deleteSelectedItem();
    pendingSourceNodeId = null;
});