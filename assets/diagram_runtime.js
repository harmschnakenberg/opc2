window.DiagramRuntime = (function () {
    function evalExpr(expr, rawValue) {
        const text = String(expr || "").trim();
        if (!text) {
            if (typeof rawValue === "boolean") return rawValue;
            if (typeof rawValue === "number") return rawValue !== 0;
            const s = String(rawValue ?? "").trim().toLowerCase();
            return s === "true" || s === "1" || s === "on" || s === "yes";
        }
        const num = Number(rawValue);
        const valTok = Number.isFinite(num) ? String(num) : (rawValue ? "1" : "0");
        const replaced = text.replace(/\b(Tag|tag|value)\b/g, valTok);
        if (!/^[0-9+\-*/.<>=!&|()\s]+$/.test(replaced)) return false;
        const tokens = replaced.match(/&&|\|\||==|!=|<=|>=|[()<>]|\d+(?:\.\d+)?/g) || [];
        let pos = 0;

        function parseOr() {
            let left = parseAnd();
            while (tokens[pos] === "||") {
                pos++;
                left = left || parseAnd();
            }
            return left;
        }
        function parseAnd() {
            let left = parseCmp();
            while (tokens[pos] === "&&") {
                pos++;
                left = left && parseCmp();
            }
            return left;
        }
        function parseCmp() {
            let left = parsePrimary();
            const op = tokens[pos];
            if (["==", "!=", "<=", ">=", "<", ">"].includes(op)) {
                pos++;
                const right = parsePrimary();
                if (op === "==") return left === right;
                if (op === "!=") return left !== right;
                if (op === "<=") return left <= right;
                if (op === ">=") return left >= right;
                if (op === "<") return left < right;
                if (op === ">") return left > right;
            }
            return Boolean(left);
        }
        function parsePrimary() {
            const tok = tokens[pos];
            if (tok === "(") {
                pos++;
                const v = parseOr();
                if (tokens[pos] === ")") pos++;
                return v ? 1 : 0;
            }
            pos++;
            const n = Number(tok);
            return Number.isFinite(n) ? n : 0;
        }
        return Boolean(parseOr());
    }

    function formatValue(rawValue) {
        if (rawValue === null || rawValue === undefined) return "-";
        const n = Number(rawValue);
        if (!Number.isFinite(n)) return String(rawValue);
        return Number.isInteger(n) ? n.toFixed(0) : n.toFixed(2);
    }

    function setTargetsStyle(root, selectorList, prop, value) {
        for (const sel of selectorList) {
            root.querySelectorAll(sel).forEach((el) => {
                el.style[prop] = value;
            });
        }
    }

    function applyItemAnimations(root, item, liveMap, tagUnits, badgeStateMap, isBadge) {
        const anim = item.animations || {};

        // Sichtbarkeit
        if (anim.visible?.enabled && anim.visible.tag_id) {
            const entry = liveMap[anim.visible.tag_id];
            const visible = entry ? evalExpr(anim.visible.expr, entry.value) : true;
            root.style.display = visible ? "" : "none";
        } else {
            root.style.display = "";
        }

        // Füllfarbe
        if (anim.fill?.enabled && anim.fill.tag_id) {
            const entry = liveMap[anim.fill.tag_id];
            const active = entry ? evalExpr(anim.fill.expr, entry.value) : false;
            const color = active
                ? (anim.fill.true_color || "#22c55e")
                : (anim.fill.false_color || "#64748b");
            setTargetsStyle(root, [".bg", ".fill", ".gb"], "fill", color);
        }

        // Linienfarbe
        if (anim.line?.enabled && anim.line.tag_id) {
            const entry = liveMap[anim.line.tag_id];
            const active = entry ? evalExpr(anim.line.expr, entry.value) : false;
            const color = active
                ? (anim.line.true_color || "#38bdf8")
                : (anim.line.false_color || "#94a3b8");
            setTargetsStyle(root, [".line"], "stroke", color);
        }

        // Behälter-Füllstand (0..100%)
        if (anim.level?.enabled && anim.level.tag_id) {
            const entry = liveMap[anim.level.tag_id];
            const rawPct = entry ? Number(entry.value) : 0;
            const pct = Number.isFinite(rawPct) ? Math.max(0, Math.min(100, rawPct)) : 0;
            const levelEl = root.querySelector(".level");
            if (levelEl) {
                const baseY = Number(levelEl.dataset.baseY ?? levelEl.getAttribute("y") ?? -41);
                const baseH = Number(levelEl.dataset.baseH ?? levelEl.getAttribute("height") ?? 82);
                levelEl.dataset.baseY = String(baseY);
                levelEl.dataset.baseH = String(baseH);
                const fillH = (baseH * pct) / 100;
                levelEl.setAttribute("height", String(fillH));
                levelEl.setAttribute("y", String(baseY + (baseH - fillH)));
            }
        }

        // Wertanzeige + Einheit aus Tag-Konfiguration
        if (anim.value?.enabled && anim.value.tag_id) {
            const entry = liveMap[anim.value.tag_id];
            const valEl = root.querySelector(".value");
            const unitEl = root.querySelector(".unit");
            if (valEl) valEl.textContent = entry ? formatValue(entry.value) : "-";
            if (unitEl) unitEl.textContent = tagUnits[anim.value.tag_id] || "";
        }

        // Blinken / Alarm-Badge-Status
        if (isBadge) {
            const badgeTagId = anim.blink?.tag_id || anim.fill?.tag_id || item.tag_id;
            const st = badgeTagId ? badgeStateMap[badgeTagId] : null;
            root.classList.remove("badge-unacked", "badge-acked", "badge-bad");
            if (st === "active_unacked") {
                root.classList.add("badge-unacked");
                root.style.visibility = "visible";
            } else if (st === "active_acked") {
                root.classList.add("badge-acked");
                root.style.visibility = "visible";
            } else if (st === "bad_quality") {
                root.classList.add("badge-bad");
                root.style.visibility = "visible";
            } else {
                root.style.visibility = "hidden";
            }
        } else if (anim.blink?.enabled) {
            const entry = anim.blink.tag_id ? liveMap[anim.blink.tag_id] : null;
            const shouldBlink = entry ? evalExpr(anim.blink.expr, entry.value) : false;
            root.classList.toggle("symbol-blink", shouldBlink);
        }
    }

    return { applyItemAnimations };
})();
