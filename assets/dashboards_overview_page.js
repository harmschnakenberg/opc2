const dashboardsGrid = document.getElementById("dashboardsGrid");

(async function init() {
    const resp = await fetch("/api/dashboards", { credentials: "same-origin" });
    if (resp.status === 401) {
        window.location.href = "/admin";
        return;
    }
    if (!resp.ok) {
        dashboardsGrid.innerHTML = `<div class="muted">Dashboards konnten nicht geladen werden (${resp.status}).</div>`;
        return;
    }
    const list = await resp.json();
    dashboardsGrid.innerHTML = "";
    if (!Array.isArray(list) || list.length === 0) {
        dashboardsGrid.innerHTML = `<div class="muted">Noch keine Dashboards konfiguriert.</div>`;
        return;
    }
    for (const d of list) {
        let count = 0;
        try {
            const arr = JSON.parse(d.widgets_json);
            if (Array.isArray(arr)) count = arr.length;
        } catch (_) { }
        const card = document.createElement("div");
        card.className = "card";
        card.innerHTML = `
    <div>
        <h2>${d.title}</h2>
        <div class="muted">Dashboard #${d.id} · ${count} Widget(s)</div>
    </div>
    <div>
        <a class="btn" href="/dashboard/${d.id}">Dashboard öffnen</a>
    </div>
    `;
        dashboardsGrid.appendChild(card);
    }
})();
