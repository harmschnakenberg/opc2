
(async () => {
    const authResponse = await fetch("/api/auth/me", { credentials: "same-origin" });
    if (!authResponse.ok) return;

    const toast = document.createElement("aside");
    toast.className = "notification-toast";
    toast.setAttribute("role", "alert");
    toast.setAttribute("aria-live", "assertive");
    toast.innerHTML = `
        <a class="notification-toast-header" href="/logs">
          <strong></strong>
          <button type="button" aria-label="Benachrichtigung schließen">×</button>
        </a>
        <div></div>
      `;
    const message = toast.querySelector("strong");
    const actionHint = toast.querySelector("div:last-child");
    toast.querySelector("button").addEventListener("click", () => toast.classList.remove("visible"));
    document.body.appendChild(toast);

    const stream = new EventSource("/api/notifications/stream");
    stream.addEventListener("notification", (event) => {
        try {
            const notification = JSON.parse(event.data);
            if (notification.kind !== "server_unreachable" && notification.kind !== "alarm_triggered") return;
            const titlePrefix = notification.title ? `${notification.title}: ` : "";
            const msgText = typeof notification.message === "string" ? notification.message : "";
            message.textContent = `${titlePrefix}${msgText}`.trim();
            actionHint.textContent = typeof notification.action_hint === "string" ? notification.action_hint : "";
            toast.classList.add("visible");

            refreshAlarmNavIndicator();
        } catch (error) {
            console.error("Systembenachrichtigung konnte nicht verarbeitet werden:", error);
        }
    });
})().catch((error) => console.error("Benachrichtigungskanal konnte nicht gestartet werden:", error));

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

function setAlarmNavIndicator(activeAlarmsCount) {
    const navLink = document.querySelector('nav.topbar a[href="/logs"]');
    if (navLink) {
        navLink.title = (Number.isInteger(activeAlarmsCount) && activeAlarmsCount > 0 ? activeAlarmsCount + " " : "") + "Alarme"
        navLink.classList.toggle("alarm-active", activeAlarmsCount > 0);
    }
}

async function refreshAlarmNavIndicator() {
    const navLink = document.querySelector('nav.topbar a[href="/logs"]');
    if (!navLink) return;
    try {
        const resp = await apiFetch("/api/logs/alarms/active");
        if (!resp.ok) {
            navLink.classList.remove("alarm-active");
            return;
        }
        const list = await resp.json();
        setAlarmNavIndicator(Array.isArray(list) ? list.length : 0);
    } catch (err) {
        console.warn("Alarm wird angezeigt FEHLER " + err);
        navLink.classList.remove("alarm-active");
    }
}

setInterval(() => {
    refreshAlarmNavIndicator();
}, 3000);

refreshAlarmNavIndicator();
