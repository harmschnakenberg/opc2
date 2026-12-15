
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
        showStatus("Benutzerliste konnte nicht geladen werden (" + http_status_text(resp.status) + ").", true);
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
