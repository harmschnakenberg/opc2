
const metaUsername = document.getElementById("metaUsername");
const metaUserId = document.getElementById("metaUserId");
const metaRole = document.getElementById("metaRole");
const sysPlcCount = document.getElementById("sysPlcCount");
const sysRejectedCount = document.getElementById("sysRejectedCount");
const notificationsBody = document.getElementById("notificationsBody");

function formatTs(val) {
    if (!val) return "-";
    const ms = typeof val === "number" ? val : Date.parse(val);
    if (Number.isNaN(ms)) return String(val);
    return new Date(ms).toISOString().replace("T", " ").slice(0, 19);
}

async function loadSystemOverview() {
    if (currentUser) {
        metaUsername.textContent = currentUser.username;
        metaUserId.textContent = String(currentUser.id);
        metaRole.innerHTML = `<code>${escapeHtml(currentUser.role)}</code>`;
    }

    const [plcsResp, rejectedResp, notifResp] = await Promise.all([
        apiFetch("/api/plcs"),
        apiFetch("/api/certs/rejected"),
        apiFetch("/api/notifications"),
    ]);

    if (plcsResp.ok) {
        const plcs = await plcsResp.json();
        sysPlcCount.textContent = String(Array.isArray(plcs) ? plcs.length : 0);
    } else {
        sysPlcCount.textContent = "Fehler (" + plcsResp.status + ")";
    }

    if (rejectedResp.ok) {
        const rejected = await rejectedResp.json();
        sysRejectedCount.textContent = String(Array.isArray(rejected) ? rejected.length : 0);
    } else {
        sysRejectedCount.textContent = "Fehler (" + rejectedResp.status + ")";
    }

    notificationsBody.innerHTML = "";
    if (!notifResp.ok) {
        notificationsBody.innerHTML = `<tr><td colspan="3" class="muted">Benachrichtigungen konnten nicht geladen werden (${notifResp.status}).</td></tr>`;
        return;
    }

    const notifications = await notifResp.json();
    const notificationsCount = Array.isArray(notifications) ? notifications.length : 0;
    const recent = Array.isArray(notifications) ? notifications.slice(-10).reverse() : [];
    if (recent.length === 0) {
        notificationsBody.innerHTML = `<tr><td colspan="3" class="muted">Keine Systembenachrichtigungen vorhanden.</td></tr>`;
        return;
    }

    for (const n of recent) {

        console.log("Benachrichtungsart: " + n.kind);
        if (n.kind == "alarm_triggered") {
            continue; //Alarme nicht in "Aktuelle Systembenachrichtigungen"
        }

        const tr = document.createElement("tr");
        const ts = n.timestamp_ms ?? n.created_at_ms ?? n.timestamp ?? null;
        let level;
        switch (n.level ?? n.severity) {
            case "info":
                level = "Info";
                break;
            case "warning":
                level = "Warnung";
                break;
            case "error":
                level = "Fehler";
                break;
            default:
                level = "Info";
        }

        tr.innerHTML = `
            <td>${escapeHtml(formatTs(ts))}</td>
            <td><code>${escapeHtml(level)}</code></td>
          `;
        const messageCell = document.createElement("td");
        const messageTitle = document.createElement("div");
        const messageText = document.createElement("div");

        messageText.style.color = "var(--accent)";
        messageText.style.display = "none";
        messageText.textContent = typeof n.message === "string" ? n.message : "";

        messageTitle.textContent = typeof n.title === "string" ? n.title : "";
        messageTitle.style.cursor = "pointer";
        messageTitle?.addEventListener("click", () => {
            toggleDisplay(messageText);
        });

        messageTitle.appendChild(messageText);
        messageCell.appendChild(messageTitle);

        if (typeof n.action_hint === "string" && n.action_hint.length > 0) {
            const actionHint = document.createElement("div");
            actionHint.className = "muted";
            actionHint.textContent = n.action_hint;
            messageCell.appendChild(actionHint);
        }

        tr.appendChild(messageCell);
        notificationsBody.appendChild(tr);
    }
}

function toggleDisplay(x) {
    if (x.style.display === "none") {
        x.style.display = "block";
    } else {
        x.style.display = "none";
    }
}

document.getElementById("refreshOverviewBtn").addEventListener("click", loadSystemOverview);

async function onAuthenticated() {
    await loadSystemOverview();
}
