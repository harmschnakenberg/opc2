const setpointId = parseInt(window.location.pathname.split("/").filter(Boolean).pop(), 10);
const spBody = document.getElementById("spBody");
const msgBox = document.getElementById("msgBox");

let items = [];
let liveMap = {};
let draftValues = {};
let dirtyInputs = {};

function showMsg(text, isErr = false) {
    msgBox.textContent = text;
    msgBox.className = "msg " + (isErr ? "err" : "ok");
}

function escapeHtml(s) {
    return String(s ?? "")
        .replaceAll("&", "&amp;")
        .replaceAll("<", "&lt;")
        .replaceAll(">", "&gt;")
        .replaceAll('"', "&quot;");
}

function fmtNum(v) {
    if (v === null || v === undefined || !Number.isFinite(Number(v))) return "-";
    const n = Number(v);
    return Number.isInteger(n) ? n.toFixed(0) : n.toFixed(2);
}

function getInitialSetpointValue(item) {
    const spEntry = liveMap[item.setpoint_tag_id];
    if (spEntry && Number.isFinite(Number(spEntry.value))) {
        return String(Number(spEntry.value));
    }
    return String(item.min_val);
}

function buildRowsOnce() {
    spBody.innerHTML = "";
    if (!Array.isArray(items) || items.length === 0) {
        spBody.innerHTML = `<tr><td colspan="5" class="muted">Keine Sollwert-Zeilen konfiguriert.</td></tr>`;
        return;
    }

    for (const item of items) {
        if (draftValues[item.id] === undefined) {
            draftValues[item.id] = getInitialSetpointValue(item);
        }

        const spUnit = item.setpoint_unit || "";
        const canWrite = Boolean(item.can_write);

        const tr = document.createElement("tr");
        tr.setAttribute("data-row-id", String(item.id));
        tr.innerHTML = `
          <td>
            <strong>${escapeHtml(item.description)}</strong>
            <div class="muted">${escapeHtml(item.setpoint_tag_name)}</div>
          </td>
          <td>
            <div class="actual-box">
              <span data-act-val="${item.id}">-</span>
              ${item.actual_unit ? `<span class="muted">${escapeHtml(item.actual_unit)}</span>` : ""}
            </div>
          </td>
          <td>
            <div class="tooltip setpoint-box ${canWrite ? "" : "locked"}">
              <input type="number" step="any" data-inp="${item.id}" value="${escapeHtml(draftValues[item.id])}" ${canWrite ? "" : "disabled"} />
              ${spUnit ? `<span class="setpoint-unit">${escapeHtml(spUnit)}</span>` : ""}
              <span class="tooltiptext">
                <div>${item.min_val} .. ${item.max_val}</div>
                <div class="muted">Mindestrolle: <code>${escapeHtml(item.min_write_role)}</code></div>
              </span>
            </div>
          </td>
          <td>
            <div>${item.min_val} .. ${item.max_val}</div>
            <div class="muted">Mindestrolle: <code>${escapeHtml(item.min_write_role)}</code></div>
          </td>
          <td>
            <button class="primary" type="button" data-send="${item.id}" ${canWrite ? "" : "disabled"}>Senden</button>
          </td>
        `;

        const inp = tr.querySelector(`input[data-inp="${item.id}"]`);
        inp.addEventListener("input", () => {
            draftValues[item.id] = inp.value;
            dirtyInputs[item.id] = true;
        });
        inp.addEventListener("blur", () => {
            if (inp.value.trim() === "") {
                dirtyInputs[item.id] = false;
                draftValues[item.id] = getInitialSetpointValue(item);
                inp.value = draftValues[item.id];
            }
        });
        inp.addEventListener("keydown", (e) => {
            if (e.key === "Enter") {
                e.preventDefault();
                sendSetpoint(item, inp);
            }
        });

        const sendBtn = tr.querySelector(`button[data-send="${item.id}"]`);
        sendBtn.addEventListener("click", () => sendSetpoint(item, inp));

        spBody.appendChild(tr);
    }

    updateLiveValuesInPlace();
}

function updateLiveValuesInPlace() {
    if (!Array.isArray(items)) return;

    for (const item of items) {
        const actEntry = liveMap[item.actual_tag_id];
        const actEl = spBody.querySelector(`[data-act-val="${item.id}"]`);
        if (actEl) {
            actEl.textContent = actEntry ? fmtNum(actEntry.value) : "-";
        }

        const inp = spBody.querySelector(`input[data-inp="${item.id}"]`);
        if (inp) {
            const isFocused = document.activeElement === inp;
            const isDirty = Boolean(dirtyInputs[item.id]);
            if (!isFocused && !isDirty) {
                const nextVal = getInitialSetpointValue(item);
                draftValues[item.id] = nextVal;
                if (inp.value !== nextVal) {
                    inp.value = nextVal;
                }
            }
        }
    }
}

async function sendSetpoint(item, inp) {
    const val = parseFloat(inp.value);
    if (!Number.isFinite(val)) {
        showMsg("Bitte einen gültigen Zahlenwert eingeben.", true);
        return;
    }
    if (val < item.min_val || val > item.max_val) {
        showMsg(
            `Wert ${val} liegt außerhalb des erlaubten Bereichs [${item.min_val} .. ${item.max_val}] für '${item.description}'.`,
            true
        );
        return;
    }

    const resp = await fetch(`/api/setpoints/items/${item.id}/write`, {
        method: "POST",
        credentials: "same-origin",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ value: val }),
    });

    if (resp.ok) {
        draftValues[item.id] = String(val);
        dirtyInputs[item.id] = false;
        showMsg(`Sollwert ${val} für '${item.description}' gesendet.`);
    } else {
        showMsg((await resp.text()) || `Schreiben fehlgeschlagen (${resp.status}).`, true);
    }
}

async function pollLive() {
    const ids = [...new Set(items.flatMap((i) => [i.actual_tag_id, i.setpoint_tag_id]).filter(Boolean))];
    if (ids.length === 0) return;
    const resp = await fetch(`/api/live-values?tag_ids=${encodeURIComponent(ids.join(","))}`, {
        credentials: "same-origin",
    });
    if (resp.ok) {
        const list = await resp.json();
        for (const entry of list) {
            liveMap[entry.tag_id] = entry;
        }
        updateLiveValuesInPlace();
    }
}

(async function init() {
    const resp = await fetch(`/api/setpoints/${setpointId}`, { credentials: "same-origin" });
    if (resp.status === 401) {
        window.location.href = "/admin";
        return;
    }
    if (!resp.ok) {
        document.getElementById("spTitle").textContent = "Sollwert-Seite nicht gefunden";
        return;
    }
    const data = await resp.json();
    document.getElementById("spTitle").textContent = data.title;
    document.title = data.title + " – Sollwerte";
    document.getElementById("spSub").textContent = `Setpoint-Seite #${data.id}`;
    items = data.items || [];
    buildRowsOnce();
    await pollLive();
    setInterval(pollLive, 1000);
})();