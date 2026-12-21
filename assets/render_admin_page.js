const statusBox = document.getElementById("statusBox");
const loginCard = document.getElementById("loginCard");
const appSection = document.getElementById("appSection");
const logoutBtn = document.getElementById("logoutBtn");
const reloadWorkerBtn = document.getElementById("reloadWorkerBtn");
const sessionInfo = document.getElementById("sessionInfo");
const notificationToast = document.getElementById("notificationToast");
const notificationToastMessage = document.getElementById("notificationToastMessage");
const notificationToastActionHint = document.getElementById("notificationToastActionHint");
let notificationStream = null;
let currentUser = null;
window.currentUserRole = "viewer";

function showSystemNotification(notification) {
    // const isServerUnreachable = notification.kind === "server_unreachable";
    const isAlarmTriggered = notification.kind === "alarm_triggered";
    // if (!isServerUnreachable && !isAlarmTriggered) return;

    const category = notification.category ? `${notification.category}: ` : "";
    const titlePrefix = notification.title ? `${notification.title}: ` : "";
    const msgText = typeof notification.message === "string" ? notification.message : "";

    notificationToastMessage.textContent = `${titlePrefix}${msgText}`.trim();
    notificationToastActionHint.textContent = typeof notification.action_hint === "string" ? notification.action_hint : "";
    notificationToast.classList.add("visible");

    if (isAlarmTriggered && typeof refreshAlarmNavIndicator === "function") {
        refreshAlarmNavIndicator();
    }
}

function connectNotificationStream() {
    if (notificationStream) return;
    notificationStream = new EventSource("/api/notifications/stream");
    notificationStream.addEventListener("notification", (event) => {
        {
            try {
                showSystemNotification(JSON.parse(event.data));
            } catch (error) {
                console.error("Systembenachrichtigung konnte nicht verarbeitet werden:", error);
            }
        }
    })
}

document.getElementById("dismissNotificationToast").addEventListener("click", () => {
    notificationToast.classList.remove("visible");
});

function showStatus(msg, isError = false) {
    statusBox.textContent = msg;
    statusBox.className = "status " + (isError ? "err" : "ok");
}

function clearStatus() {
    statusBox.className = "status";
    statusBox.textContent = "";
}

function escapeHtml(value) {
    return String(value ?? "")
        .replaceAll("&", "&amp;")
        .replaceAll("<", "&lt;")
        .replaceAll(">", "&gt;")
        .replaceAll('"', "&quot;");
}

function http_status_text(status_code) {
    switch (status_code) {
        case 200: return "200 Anfrage war erfolgreich";
        case 201: return "201 Ressource wurde erfolgreich erstellt";
        case 204: return "204 Anfrage war erfolgreich, aber kein Inhalt vorhanden";
        case 400: return "400 Ungültige Anfrage";
        case 401: return "401 Nicht autorisiert";
        case 403: return "403 Zugriff verweigert";
        case 404: return "404 Ressource nicht gefunden";
        case 409: return "409 Conflict";
        case 429: return "429 Zu viele Anfragen (Rate-Limit)";
        case 500: return "500 Interner Serverfehler";
        case 502: return "502 Ungültige Antwort vom Upstream-Server";
        case 503: return "503 Server vorübergehend überlastet oder in Wartung";
        case 504: return "504 Gateway Timeout";
        default: return "500 Unknown Status";
    }
}

async function apiFetch(url, options = {}) {
    const isBinary = options.body instanceof ArrayBuffer || options.body instanceof Uint8Array || options.body instanceof Blob;
    const defaultHeaders = isBinary ? {}
        : { "Content-Type": "application/json" };
    return fetch(url, {
        credentials: "same-origin",
        headers: { ...defaultHeaders, ...(options.headers || {}) },
        ...options,
    });
}

async function refreshCurrentUserRole() {
    try {
        const resp = await apiFetch("/api/auth/me");
        if (resp.ok) {
            {
                const me = await resp.json();
                window.currentUserRole = String(me.role || "viewer").toLowerCase();
                return me;
            }
        }
    } catch (_) { }
    window.currentUserRole = "viewer";
    return null;
}

async function checkSession() {
    const me = await refreshCurrentUserRole();
    if (me) {
        currentUser = me;
        loginCard.classList.add("hidden");
        appSection.classList.remove("hidden");
        logoutBtn.classList.remove("hidden");
        reloadWorkerBtn.classList.toggle("hidden", window.currentUserRole !== "admin");
        sessionInfo.textContent = `Angemeldet als ${currentUser.username} (${currentUser.role})`;
        connectNotificationStream();
        await refreshAlarmNavIndicator();
        if (typeof onAuthenticated === "function") {
            await onAuthenticated();
        }
    } else {
        currentUser = null;
        window.currentUserRole = "viewer";
        loginCard.classList.remove("hidden");
        appSection.classList.add("hidden");
        logoutBtn.classList.add("hidden");
        reloadWorkerBtn.classList.add("hidden");
        sessionInfo.textContent = "Nicht angemeldet";
        if (notificationStream) {
            notificationStream.close();
            notificationStream = null;
        }
    }
}

function isLogsActiveAlarmPollingOwner() {
    return window.location.pathname === "/logs" &&
        typeof activeTab !== "undefined" &&
        activeTab === "active" &&
        !document.hidden;
}


function setAlarmNavIndicator(hasActiveAlarms) {
    const navLink = document.querySelector('nav.topbar a[href="/logs"]');
    if (navLink) {
        navLink.classList.toggle("alarm-active", hasActiveAlarms);
    }
}

async function refreshAlarmNavIndicator() {
    if (isLogsActiveAlarmPollingOwner()) return;
    const navLink = document.querySelector('nav.topbar a[href="/logs"]');
    if (!navLink) return;
    try {
        const resp = await apiFetch("/api/logs/alarms/active");
        if (!resp.ok) {
            navLink.classList.remove("alarm-active");
            return;
        }
        const list = await resp.json();
        const hasActive = Array.isArray(list) && list.length > 0;
        setAlarmNavIndicator(hasActive);
    } catch (_) {
        navLink.classList.remove("alarm-active");
    }
}

setInterval(() => {
    if (currentUser && !isLogsActiveAlarmPollingOwner()) {
        refreshAlarmNavIndicator();
    }
}, 3000);


document.getElementById("loginForm").addEventListener("submit", async (e) => {
    e.preventDefault();
    clearStatus();
    const username = document.getElementById("loginUser").value.trim();
    const password = document.getElementById("loginPass").value;
    const resp = await apiFetch("/api/auth/login", {
        method: "POST",
        body: JSON.stringify({ username, password }),

    });
    if (resp.ok) {
        {
            document.getElementById("loginPass").value = "";
            showStatus("Erfolgreich angemeldet.");
            await checkSession();
        }
    } else {
        {
            showStatus((await resp.text()) || "Login fehlgeschlagen.", true);
        }
    }
});

logoutBtn.addEventListener("click", async () => {
    clearStatus();
    await apiFetch("/api/auth/logout", { method: "POST" });
    showStatus("Abgemeldet.");
    await checkSession();
});

reloadWorkerBtn.addEventListener("click", async () => {
    clearStatus();
    const resp = await apiFetch("/api/reload", { method: "POST" });
    if (resp.ok) {
        const data = await resp.json();
        showStatus(`OPC-UA Worker-Reload ausgelöst (Generation ${data.generation}).`);
    } else {
        showStatus((await resp.text()) || "Reload fehlgeschlagen.", true);
    }
});
