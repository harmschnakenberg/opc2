use super::render_admin_page;
use axum::response::Html;

/// Liefert die Protokoll-/Alarmseite mit den Tabs:
/// - Aktuelle Alarme (inkl. Quittierung)
/// - Historische Alarme (inkl. Ereignisse & Kategoriefilter)
/// - Sollwertänderungen
pub(crate) async fn logs_page() -> Html<String> {
    let main_html = r##"<!-- html -->
      <section class="card">
        <div class="actions" style="margin-bottom:1rem; border-bottom:1px solid var(--border); padding-bottom:0.75rem;">
          <button id="tabActiveBtn" type="button" class="small">Aktuelle Alarme</button>
          <button id="tabHistoryBtn" type="button" class="secondary small">Historische Alarme</button>
          <button id="tabSetpointsBtn" type="button" class="secondary small">Sollwertänderungen</button>
        </div>

        <div class="grid-3" style="align-items:end; margin-bottom:0.75rem;">
          <div>
            <label for="filterDesc">Beschreibung (Tag-Name)</label>
            <input id="filterDesc" placeholder="Nach Beschreibung filtern..." style="margin-bottom:0;" />
          </div>
          <div>
            <label for="filterFrom">Von (Zeitstempel)</label>
            <input id="filterFrom" type="datetime-local" style="margin-bottom:0;" />
          </div>
          <div>
            <label for="filterTo">Bis (Zeitstempel)</label>
            <input id="filterTo" type="datetime-local" style="margin-bottom:0;" />
          </div>
        </div>

        <div style="display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:0.75rem; margin-bottom:1rem;">
          <div class="actions">
            <button id="applyFiltersBtn" type="button" class="small">Filter anwenden</button>
            <button id="reset24hBtn" type="button" class="secondary small">Letzte 24h</button>
            <button id="refreshLogsBtn" type="button" class="secondary small">Aktualisieren</button>
          </div>
          <div id="historyCategoryFilters" class="actions hidden">
            <label style="display:inline-flex; align-items:center; gap:0.35rem; margin:0; color:var(--text); cursor:pointer;">
              <input id="catP1" type="checkbox" checked style="width:auto; margin:0;" />
              <span class="log-clr-came">Priorität 1</span>
            </label>
            <label style="display:inline-flex; align-items:center; gap:0.35rem; margin:0; color:var(--text); cursor:pointer;">
              <input id="catP2" type="checkbox" checked style="width:auto; margin:0;" />
              <span class="log-clr-came">Priorität 2</span>
            </label>
            <label style="display:inline-flex; align-items:center; gap:0.35rem; margin:0; color:var(--text); cursor:pointer;">
              <input id="catEvent" type="checkbox" checked style="width:auto; margin:0;" />
              <span class="log-clr-event">Ereignisse</span>
            </label>
          </div>
        </div>

        <!-- TAB 1: AKTUELLE ALARME -->
        <div id="panelActive">
          <div class="grid-2" style="margin-bottom:0.75rem;">
            <div>
              <label for="filterActivePrio">Priorität filtern</label>
              <select id="filterActivePrio" style="margin-bottom:0;">
                <option value="all" selected>Alle Prioritäten (1 &amp; 2)</option>
                <option value="alarm_p1">Priorität 1</option>
                <option value="alarm_p2">Priorität 2</option>
              </select>
            </div>
            <div>
              <label for="filterActiveUser">Benutzer (ACK)</label>
              <input id="filterActiveUser" placeholder="Nach Benutzer filtern..." style="margin-bottom:0;" />
            </div>
          </div>

          <div class="actions" style="margin-bottom:0.75rem;">
            <button id="ackSelectedBtn" type="button" class="small">Ausgewählte Alarme quittieren</button>
          </div>

          <table>
            <thead>
              <tr>
                <th style="width:36px;"><input id="selectAllActive" type="checkbox" style="width:auto; margin:0;" /></th>
                <th>Zeit</th>
                <th>Priorität</th>
                <th>Benutzer</th>
                <th>Beschreibung</th>
              </tr>
            </thead>
            <tbody id="activeAlarmsBody"></tbody>
          </table>
        </div>

        <!-- TAB 2: HISTORISCHE ALARME & EREIGNISSE -->
        <div id="panelHistory" class="hidden">
          <div class="grid-2" style="margin-bottom:0.75rem;">
            <div>
              <label for="filterHistPrio">Priorität / Typ filtern</label>
              <select id="filterHistPrio" style="margin-bottom:0;">
                <option value="all" selected>Alle</option>
                <option value="1">Priorität 1</option>
                <option value="2">Priorität 2</option>
                <option value="event">Ereignis</option>
              </select>
            </div>
            <div>
              <label for="filterHistDesc">Beschreibung</label>
              <input id="filterHistDesc" placeholder="Nach Beschreibung filtern..." style="margin-bottom:0;" />
            </div>
          </div>

          <table>
            <thead>
              <tr>
                <th>Zeit</th>
                <th>Priorität</th>
                <th>Benutzer</th>
                <th>Beschreibung</th>
              </tr>
            </thead>
            <tbody id="historyAlarmsBody"></tbody>
          </table>
        </div>

        <!-- TAB 3: SOLLWERTÄNDERUNGEN -->
        <div id="panelSetpoints" class="hidden">
          <div class="grid-2" style="margin-bottom:0.75rem;">
            <div>
              <label for="filterSpUser">Benutzer / Quelle</label>
              <input id="filterSpUser" placeholder="Benutzer oder 'plc' filtern..." style="margin-bottom:0;" />
            </div>
          </div>

          <table>
            <thead>
              <tr>
                <th>Zeit</th>
                <th>Beschreibung</th>
                <th>Alter Wert</th>
                <th>Neuer Wert</th>
                <th>Benutzer / Quelle</th>
              </tr>
            </thead>
            <tbody id="setpointLogsBody"></tbody>
          </table>
        </div>
      </section>

      <style>
        .log-clr-came { color: #ef4444; font-weight: 600; }
        .log-clr-ack { color: #3b82f6; font-weight: 600; }
        .log-clr-went { color: #22c55e; font-weight: 600; }
        .log-clr-event { color: #eab308; font-weight: 600; }
        .log-clr-setpoint { color: #e2e8f0; font-weight: 600; }
      </style>
    "##;

    let page_script = r##"//js
      let activeTab = "active";

      const tabActiveBtn = document.getElementById("tabActiveBtn");
      const tabHistoryBtn = document.getElementById("tabHistoryBtn");
      const tabSetpointsBtn = document.getElementById("tabSetpointsBtn");

      const panelActive = document.getElementById("panelActive");
      const panelHistory = document.getElementById("panelHistory");
      const panelSetpoints = document.getElementById("panelSetpoints");
      const historyCategoryFilters = document.getElementById("historyCategoryFilters");

      const filterDesc = document.getElementById("filterDesc");
      const filterFrom = document.getElementById("filterFrom");
      const filterTo = document.getElementById("filterTo");

      const filterActivePrio = document.getElementById("filterActivePrio");
      const filterActiveUser = document.getElementById("filterActiveUser");
      const activeAlarmsBody = document.getElementById("activeAlarmsBody");
      const selectAllActive = document.getElementById("selectAllActive");

      const filterHistPrio = document.getElementById("filterHistPrio");
      const filterHistDesc = document.getElementById("filterHistDesc");
      const historyAlarmsBody = document.getElementById("historyAlarmsBody");

      const filterSpUser = document.getElementById("filterSpUser");
      const setpointLogsBody = document.getElementById("setpointLogsBody");

       let activeTimeFilterEnabled = false;

      function toLocalInputValue(ms) {
        const d = new Date(ms);
        const pad = (n) => String(n).padStart(2, "0");
        return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
      }

      function setDefaultLast24Hours() {
        const now = Date.now();
        filterFrom.value = toLocalInputValue(now - 24 * 60 * 60 * 1000);
        filterTo.value = toLocalInputValue(now);
      }

      function parseInputMs(inputEl) {
        if (!inputEl.value) return null;
        const t = new Date(inputEl.value).getTime();
        return Number.isFinite(t) ? t : null;
      }

      function formatTs(ms) {
        if (!ms) return "–";
        return new Date(ms).toLocaleString("de-DE", {
          year: "numeric",
          month: "2-digit",
          day: "2-digit",
          hour: "2-digit",
          minute: "2-digit",
          second: "2-digit",
        });
      }

      function formatPriority(category) {
        if (category === "alarm_p1") return "1";
        if (category === "alarm_p2") return "2";
        if (category === "event") return "Ereignis";
        return category || "–";
      }

      function colorClassForLog(category, eventType) {
        if (eventType === "ack") return "log-clr-ack";
        if (eventType === "went") return "log-clr-went";
        if (category === "event" || eventType === "event") return "log-clr-event";
        return "log-clr-came";
      }

      function setActiveTab(tab) {
        activeTab = tab;
        tabActiveBtn.className = tab === "active" ? "small" : "secondary small";
        tabHistoryBtn.className = tab === "history" ? "small" : "secondary small";
        tabSetpointsBtn.className = tab === "setpoints" ? "small" : "secondary small";

        panelActive.classList.toggle("hidden", tab !== "active");
        panelHistory.classList.toggle("hidden", tab !== "history");
        panelSetpoints.classList.toggle("hidden", tab !== "setpoints");
        historyCategoryFilters.classList.toggle("hidden", tab !== "history");

        loadCurrentTab();
      }

      async function loadActiveAlarmsTab() {
        const descQ = filterDesc.value.trim();
        const prioQ = filterActivePrio.value;
        const userQ = filterActiveUser.value.trim().toLowerCase();

        const params = new URLSearchParams();
        if (prioQ !== "all") params.set("category", prioQ);
        if (descQ) params.set("name", descQ);

        const resp = await apiFetch(`/api/logs/alarms/active?${params.toString()}`);
        if (!resp.ok) {
          showStatus((await resp.text()) || "Aktuelle Alarme konnten nicht geladen werden.", true);
          return;
        }

        const list = await resp.json();
        const filtered = (Array.isArray(list) ? list : []).filter((a) => {
          if (userQ && !(a.ack_username || "").toLowerCase().includes(userQ)) return false;
          return true;
        });

        activeAlarmsBody.innerHTML = "";
        selectAllActive.checked = false;

        if (filtered.length === 0) {
          activeAlarmsBody.innerHTML = `<tr><td colspan="5" class="muted">Keine aktuellen Alarme vorhanden.</td></tr>`;
          return;
        }

        for (const a of filtered) {
          const isAck = Boolean(a.acknowledged);
          const rowCls = isAck ? "log-clr-ack" : "log-clr-came";
          const displayTs = isAck && a.ack_timestamp_ms ? a.ack_timestamp_ms : a.came_timestamp_ms;
          const displayUser = isAck ? (a.ack_username || "–") : "–";
          const tooltip = a.node_id ? `Node-ID: ${a.node_id}` : a.tag_name;

          const tr = document.createElement("tr");
          tr.innerHTML = `
            <td><input type="checkbox" class="active-alarm-cb" data-tag-id="${a.tag_id}" style="width:auto; margin:0;" /></td>
            <td class="${rowCls}">${escapeHtml(formatTs(displayTs))}</td>
            <td class="${rowCls}">${escapeHtml(formatPriority(a.category))}</td>
            <td class="${rowCls}">${escapeHtml(displayUser)}</td>
            <td class="${rowCls}" title="${escapeHtml(tooltip)}">${escapeHtml(a.tag_name)}</td>
          `;
          activeAlarmsBody.appendChild(tr);
        }
      }

      async function loadHistoryTab() {
        const topDescQ = filterDesc.value.trim().toLowerCase();
        const histDescQ = filterHistDesc.value.trim().toLowerCase();
        const combinedDescQ = [topDescQ, histDescQ].filter(Boolean);
        const prioSel = filterHistPrio.value;
        const fromMs = parseInputMs(filterFrom);
        const toMs = parseInputMs(filterTo);

        const allowP1 = document.getElementById("catP1").checked;
        const allowP2 = document.getElementById("catP2").checked;
        const allowEvent = document.getElementById("catEvent").checked;

        const params = new URLSearchParams();
        const queryName = histDescQ || filterDesc.value.trim();
        if (queryName) params.set("name", queryName);
        if (fromMs !== null) params.set("from_ms", String(fromMs));
        if (toMs !== null) params.set("to_ms", String(toMs));

        const resp = await apiFetch(`/api/logs/alarms/history?${params.toString()}`);
        if (!resp.ok) {
          showStatus((await resp.text()) || "Historische Einträge konnten nicht geladen werden.", true);
          return;
        }

        const list = await resp.json();
        const filtered = (Array.isArray(list) ? list : []).filter((row) => {
          if (row.category === "alarm_p1" && !allowP1) return false;
          if (row.category === "alarm_p2" && !allowP2) return false;
          if (row.category === "event" && !allowEvent) return false;

          if (prioSel === "1" && row.category !== "alarm_p1") return false;
          if (prioSel === "2" && row.category !== "alarm_p2") return false;
          if (prioSel === "event" && row.category !== "event") return false;

          const hay = `${row.tag_name || ""} ${row.message || ""}`.toLowerCase();
          if (combinedDescQ.some((q) => !hay.includes(q))) return false;
          return true;
        });

      async function loadSetpointsTab() {
        const descQ = filterDesc.value.trim();
        const userQ = filterSpUser.value.trim().toLowerCase();
        const fromMs = parseInputMs(filterFrom);
        const toMs = parseInputMs(filterTo);

        const params = new URLSearchParams();
        if (descQ) params.set("name", descQ);
        if (fromMs !== null) params.set("from_ms", String(fromMs));
        if (toMs !== null) params.set("to_ms", String(toMs));

        const resp = await apiFetch(`/api/logs/setpoints?${params.toString()}`);
        if (!resp.ok) {
          showStatus((await resp.text()) || "Sollwertänderungen konnten nicht geladen werden.", true);
          return;
        }

        const list = await resp.json();
        const filtered = (Array.isArray(list) ? list : []).filter((r) => {
          const actor = r.username ? r.username : (r.source || "plc");
          if (userQ && !actor.toLowerCase().includes(userQ)) return false;
          return true;
        });

        setpointLogsBody.innerHTML = "";
        if (filtered.length === 0) {
          setpointLogsBody.innerHTML = `<tr><td colspan="5" class="muted">Keine Sollwertänderungen gefunden.</td></tr>`;
          return;
        }

        for (const r of filtered) {
          const unitStr = r.unit ? ` ${r.unit}` : "";
          const oldStr = r.old_value !== null && r.old_value !== undefined ? `${r.old_value}${unitStr}` : "–";
          const newStr = `${r.new_value}${unitStr}`;
          const actorStr = r.username ? `${r.username} (UI)` : (r.source || "plc");

          const tr = document.createElement("tr");
          tr.innerHTML = `
            <td><span class="log-clr-setpoint">${escapeHtml(formatTs(r.timestamp_ms))}</span></td>
            <td><span class="log-clr-setpoint">${escapeHtml(r.tag_name)}</span></td>
            <td><span class="log-clr-setpoint">${escapeHtml(oldStr)}</span></td>
            <td><span class="log-clr-setpoint">${escapeHtml(newStr)}</span></td>
            <td><span class="log-clr-setpoint">${escapeHtml(actorStr)}</span></td>
          `;
          setpointLogsBody.appendChild(tr);
        }
      }

      async function loadCurrentTab() {
        if (activeTab === "active") {
          await loadActiveAlarmsTab();
        } else if (activeTab === "history") {
          await loadHistoryTab();
        } else {
          await loadSetpointsTab();
        }
        if (typeof refreshAlarmNavIndicator === "function") {
          await refreshAlarmNavIndicator();
        }
      }

      document.getElementById("ackSelectedBtn").addEventListener("click", async () => {
        clearStatus();
        const checked = [...document.querySelectorAll(".active-alarm-cb:checked")];
        const tagIds = checked.map((cb) => parseInt(cb.getAttribute("data-tag-id"), 10)).filter(Number.isFinite);
        if (tagIds.length === 0) {
          showStatus("Bitte mindestens einen aktuellen Alarm ankreuzen.", true);
          return;
        }

        const resp = await apiFetch("/api/logs/alarms/ack", {
          method: "POST",
          body: JSON.stringify({ tag_ids: tagIds }),
        });
        if (resp.ok) {
          const data = await resp.json();
          showStatus(`${data.acknowledged_count} Alarm(e) quittiert.`);
          await loadCurrentTab();
        } else {
          showStatus((await resp.text()) || "Quittierung fehlgeschlagen.", true);
        }
      });

      selectAllActive.addEventListener("change", () => {
        document.querySelectorAll(".active-alarm-cb").forEach((cb) => {
          cb.checked = selectAllActive.checked;
        });
      });

      tabActiveBtn.addEventListener("click", () => setActiveTab("active"));
      tabHistoryBtn.addEventListener("click", () => setActiveTab("history"));
      tabSetpointsBtn.addEventListener("click", () => setActiveTab("setpoints"));

      document.getElementById("applyFiltersBtn").addEventListener("click", () => {        
        loadCurrentTab();
      });
      document.getElementById("refreshLogsBtn").addEventListener("click", loadCurrentTab);
      document.getElementById("reset24hBtn").addEventListener("click", () => {
        activeTimeFilterEnabled = false;
        setDefaultLast24Hours();
        loadCurrentTab();
      });

      filterDesc.addEventListener("input", loadCurrentTab);
      filterActivePrio.addEventListener("change", loadActiveAlarmsTab);
      filterActiveUser.addEventListener("input", loadActiveAlarmsTab);
      filterHistPrio.addEventListener("change", loadHistoryTab);      
      filterHistDesc.addEventListener("input", loadHistoryTab);
      filterSpUser.addEventListener("input", loadSetpointsTab);
      document.getElementById("catP1").addEventListener("change", loadHistoryTab);
      document.getElementById("catP2").addEventListener("change", loadHistoryTab);
      document.getElementById("catEvent").addEventListener("change", loadHistoryTab);

      async function onAuthenticated() {
        setDefaultLast24Hours();
        await loadCurrentTab();
        await refreshAlarmNavIndicator();
      }
    "##;
    
    render_admin_page("Protokoll & Alarme", "logs", main_html, page_script)
}
