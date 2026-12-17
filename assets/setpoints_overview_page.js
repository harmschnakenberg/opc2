const spGrid = document.getElementById("spGrid");

(async function init() {
    const resp = await fetch("/api/setpoints", { credentials: "same-origin" });
    if (resp.status === 401) {
        window.location.href = "/admin";
        return;
    }
    if (!resp.ok) {
        spGrid.innerHTML = `<div class="muted">Sollwert-Seiten konnten nicht geladen werden (${resp.status}).</div>`;
        return;
    }
    const list = await resp.json();
    spGrid.innerHTML = "";
    if (!Array.isArray(list) || list.length === 0) {
        spGrid.innerHTML = `<div class="muted">Noch keine Sollwert-Seiten konfiguriert.</div>`;
        return;
    }
    for (const v of list) {
        const card = document.createElement("div");
        card.className = "card";
        card.innerHTML = `
    <div>
        <h2>${v.title}</h2>
        <div class="muted">Setpoint-Seite #${v.id}</div>
    </div>
    <div>
        <a class="btn" href="/setpoint/${v.id}">Sollwerte öffnen</a>
    </div>
    `;
        spGrid.appendChild(card);
    }
})();