
const chartsGrid = document.getElementById("chartsGrid");

(async function init() {
    const resp = await fetch("/api/charts", { credentials: "same-origin" });
    if (resp.status === 401) {
        window.location.href = "/admin";
        return;
    }
    if (!resp.ok) {
        chartsGrid.innerHTML = `<div class="muted">Charts konnten nicht geladen werden (${resp.status}).</div>`;
        return;
    }
    const charts = await resp.json();
    chartsGrid.innerHTML = "";
    if (!Array.isArray(charts) || charts.length === 0) {
        chartsGrid.innerHTML = `<div class="muted">Noch keine Charts konfiguriert.</div>`;
        return;
    }
    for (const c of charts) {
        let count = 0;
        try {
            const arr = JSON.parse(c.tag_ids_json);
            if (Array.isArray(arr)) count = arr.length;
        } catch (_) { }
        const card = document.createElement("div");
        card.className = "card";
        card.innerHTML = `
    <div>
        <h2>${c.title}</h2>
        <div class="muted">Chart #${c.id} · ${count} Tag(s) · Standard: ${c.default_range_hours} h</div>
    </div>
    <div>
        <a class="btn primary" href="/chart/${c.id}">Chart öffnen</a>
    </div>
    `;
        chartsGrid.appendChild(card);
    }
})();
