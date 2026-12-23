const diagramsGrid = document.getElementById("diagramsGrid");

(async function init() {
    const resp = await fetch("/api/diagrams", { credentials: "same-origin" });
    if (resp.status === 401) {
        window.location.href = "/admin";
        return;
    }
    if (!resp.ok) {
        diagramsGrid.innerHTML = `<div class="muted">Schemata konnten nicht geladen werden (${resp.status}).</div>`;
        return;
    }
    const list = await resp.json();
    diagramsGrid.innerHTML = "";
    if (!Array.isArray(list) || list.length === 0) {
        diagramsGrid.innerHTML = `<div class="muted">Noch keine Schemata konfiguriert.</div>`;
        return;
    }
    for (const d of list) {
        const card = document.createElement("div");
        card.className = "card";
        card.innerHTML = `
          <div>
            <h2>${escapeHtml(d.title)}</h2>
            <div class="muted">Schema #${d.id}</div>
          </div>
          <div>
            <a class="btn primary" href="/diagram/${d.id}">Schema öffnen</a>
          </div>
        `;
        diagramsGrid.appendChild(card);
    }
})();