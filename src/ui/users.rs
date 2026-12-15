use super::render_admin_page;
use axum::response::Html;

/// Liefert die HTML-Weboberfläche zur Benutzerverwaltung (`GET /admin/users`).
pub(crate) async fn users_admin_page() -> Html<String> {
    let main_html: &str = include_str!("../assets/users_admin_page.html");
    let page_script: &str = include_str!("../assets/users_admin_page.js");
    render_admin_page("Benutzerverwaltung", "users", main_html, page_script)

    /*
    let main_html = r##"<!-- html -->
         <section class="card">
           <h2>Benutzerkonten</h2>
           <table>
             <thead>
               <tr>
                 <th>ID</th>
                 <th>Benutzername</th>
                 <th>Rolle</th>
                 <th>Angelegt (UTC)</th>
                 <th>Aktion</th>
               </tr>
             </thead>
             <tbody id="usersBody"></tbody>
           </table>
         </section>

         <div class="grid-2">
           <section id="createUserCard" class="card">
             <h2>Neuen Benutzer anlegen</h2>
             <form id="createUserForm">
               <label for="newUsername">Benutzername</label>
               <input id="newUsername" name="username" required />
               <label for="newPassword">Passwort (mind. 8 Zeichen)</label>
               <input id="newPassword" name="password" type="password" minlength="8" required />
               <label for="newRole">Rolle</label>
               <select id="newRole" name="role">
                 <option value="viewer">Betrachter</option>
                 <option value="basic">Benutzer</option>
                 <option value="operator">Bediener</option>
                 <option value="admin">Verwalter</option>
               </select>
               <button type="submit">Benutzer erstellen</button>
             </form>
           </section>

           <section class="card">
             <h2>Eigenes Passwort ändern</h2>
             <form id="passwordForm">
               <label for="currentPassword">Aktuelles Passwort</label>
               <input id="currentPassword" name="current_password" type="password" required />
               <label for="newOwnPassword">Neues Passwort (mind. 8 Zeichen)</label>
               <input id="newOwnPassword" name="new_password" type="password" minlength="8" required />
               <button type="submit">Passwort speichern</button>
             </form>
           </section>
         </div>
       "##;
       */

    /*
    let page_script = r##"//js
      const createUserCard = document.getElementById("createUserCard");
      const usersBody = document.getElementById("usersBody");

      function formatDate(ms) {
        if (!ms) return "-";
        return new Date(ms).toISOString().replace("T", " ").slice(0, 19);
      }

      async function loadUsers() {
        if (!currentUser || currentUser.role !== "admin") {
          createUserCard.classList.add("hidden");
          usersBody.innerHTML = `<tr><td colspan="5" class="muted">Nur Administratoren können die Benutzerliste einsehen und verwalten.</td></tr>`;
          return;
        }

        createUserCard.classList.remove("hidden");
        const resp = await apiFetch("/api/users");
        if (!resp.ok) {
          showStatus("Benutzerliste konnte nicht geladen werden (" +  http_status_text(resp.status) + ").", true);
          return;
        }

        const users = await resp.json();
        usersBody.innerHTML = "";
        for (const u of users) {
          const tr = document.createElement("tr");
          const isSelf = u.id === currentUser.id;
          tr.innerHTML = `
            <td>${u.id}</td>
            <td>${escapeHtml(u.username)}</td>
            <td>${escapeHtml(u.role)}</td>
            <td>${formatDate(u.created_at_ms)}</td>
            <td>${isSelf ? '<span class="muted">Aktiver Nutzer</span>' : `<button class="danger" data-id="${u.id}" type="button">Löschen</button>`}</td>
          `;
          const delBtn = tr.querySelector("button[data-id]");
          if (delBtn) {
            delBtn.addEventListener("click", () => deleteUser(u.id, u.username));
          }
          usersBody.appendChild(tr);
        }
      }

      async function deleteUser(id, username) {
        if (!confirm(`Benutzer '${username}' (ID ${id}) wirklich löschen?`)) return;
        clearStatus();
        const resp = await apiFetch(`/api/users/${id}`, { method: "DELETE" });
        if (resp.status === 204) {
          showStatus(`Benutzer '${username}' wurde gelöscht.`);
          await loadUsers();
        } else {
          showStatus((await resp.text()) || "Löschen fehlgeschlagen.", true);
        }
      }

      document.getElementById("createUserForm").addEventListener("submit", async (e) => {
        e.preventDefault();
        clearStatus();
        const username = document.getElementById("newUsername").value.trim();
        const password = document.getElementById("newPassword").value;
        const role = document.getElementById("newRole").value;

        const resp = await apiFetch("/api/users", {
          method: "POST",
          body: JSON.stringify({ username, password, role }),
        });
        if (resp.status === 201) {
          document.getElementById("createUserForm").reset();
          showStatus(`Benutzer '${username}' wurde angelegt.`);
          await loadUsers();
        } else {
          showStatus((await resp.text()) || "Benutzer konnte nicht angelegt werden.", true);
        }
      });

      document.getElementById("passwordForm").addEventListener("submit", async (e) => {
        e.preventDefault();
        clearStatus();
        const current_password = document.getElementById("currentPassword").value;
        const new_password = document.getElementById("newOwnPassword").value;

        const resp = await apiFetch("/api/auth/password", {
          method: "PUT",
          body: JSON.stringify({ current_password, new_password }),
        });
        if (resp.status === 204) {
          document.getElementById("passwordForm").reset();
          showStatus("Passwort geändert. Aktive Sessions wurden invalidiert – bitte neu anmelden.");
          await checkSession();
        } else {
          showStatus((await resp.text()) || "Passwortänderung fehlgeschlagen.", true);
        }
      });

      async function onAuthenticated() {
        await loadUsers();
      }
    "##;

    */
}
