/* In der Datenbank wird niemals das rohe Session-Token gespeichert, sondern nur dessen SHA-256-Hash (token_hash).
 * Selbst bei einem Lesezugriff auf config.sqlite lässt sich damit keine aktive Session übernehmen.
 */

use super::DatabaseManager;
use crate::models::UserRole;
use anyhow::{anyhow, Result};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::Utc;
use rand::RngCore;
use serde::Serialize;
use sha2::{Digest, Sha256};

/// Standard-Gültigkeitsdauer einer Session (24 Stunden in Millisekunden).
pub const SESSION_TTL_MS: i64 = 24 * 60 * 60 * 1000;

/// Repräsentiert einen authentifizierten Benutzer für API-Antworten und Handler.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct AuthUser {
    pub id: i64,
    pub username: String,
    pub role: String,
}

impl AuthUser {
    pub fn parsed_role(&self) -> UserRole {
        UserRole::from_db_str(&self.role)
    }
}

/// Öffentliche Benutzer-Information für die Benutzerverwaltung (ohne Passwort-Hash).
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct UserSummary {
    pub id: i64,
    pub username: String,
    pub role: String,
    pub created_at_ms: i64,
}

/// Bildet den SHA-256-Hex-Hash eines rohen Session-Tokens.
fn hash_session_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    hex::encode(hasher.finalize())
}

/// Erzeugt ein kryptografisch zufälliges Session-Token (32 Byte = 64 Hex-Zeichen).
fn generate_raw_session_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Hasht ein Klartext-Passwort mit Argon2id.
fn hash_password(password: &str) -> Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| anyhow!("Passwort-Hashing fehlgeschlagen: {e}"))?;
    Ok(hash.to_string())
}

/// Prüft ein Klartext-Passwort gegen einen gespeicherten Argon2-Hash.
fn verify_password(password: &str, password_hash: &str) -> bool {
    let Ok(parsed_hash) = PasswordHash::new(password_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok()
}

fn required_admin_credential(
    name: &str,
    value: std::result::Result<String, std::env::VarError>,
) -> Result<String> {
    let value = value.map_err(|_| anyhow!("{name} muss für den ersten Start gesetzt sein."))?;
    if value.trim().is_empty() {
        return Err(anyhow!("{name} darf nicht leer sein."));
    }
    Ok(value)
}

impl DatabaseManager {
    /// Legt beim ersten Start einen initialen Admin-Benutzer an, falls die `users`-Tabelle leer ist.
    /// Zugangsdaten müssen beim ersten Start über `LOGGER_ADMIN_USER` und `LOGGER_ADMIN_PASS` gesetzt werden.
    pub(super) async fn ensure_initial_admin(&self) -> Result<()> {
        let user_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
            .fetch_one(&self.config_pool)
            .await?;

        if user_count > 0 {
            return Ok(());
        }

        let username =
            required_admin_credential("LOGGER_ADMIN_USER", std::env::var("LOGGER_ADMIN_USER"))?;
        let password =
            required_admin_credential("LOGGER_ADMIN_PASS", std::env::var("LOGGER_ADMIN_PASS"))?;

        self.create_user(&username, &password, "admin").await?;
        tracing::warn!("Initialer Admin-Benutzer '{}' wurde angelegt.", username);
        Ok(())
    }

    /// Legt einen neuen Benutzer mit Argon2-gehashtem Passwort an.
    pub async fn create_user(&self, username: &str, password: &str, role: &str) -> Result<i64> {
        let trimmed = username.trim();
        if trimmed.is_empty() || password.len() < 8 {
            return Err(anyhow!(
                "Benutzername darf nicht leer sein und Passwort muss mindestens 8 Zeichen haben."
            ));
        }

        let normalized_role = role.trim().to_ascii_lowercase();
        let pw_hash = hash_password(password)?;
        let now_ms = Utc::now().timestamp_millis();

        let res = sqlx::query(
            "INSERT INTO users (username, password_hash, role, created_at_ms)
             VALUES (?, ?, ?, ?)",
        )
        .bind(trimmed)
        .bind(pw_hash)
        .bind(normalized_role)
        .bind(now_ms)
        .execute(&self.config_pool)
        .await?;

        Ok(res.last_insert_rowid())
    }

    /// Prüft Benutzername und Passwort und gibt bei Erfolg den `AuthUser` zurück.
    pub async fn authenticate_user(
        &self,
        username: &str,
        password: &str,
    ) -> Result<Option<AuthUser>> {
        let row = sqlx::query_as::<_, (i64, String, String, String)>(
            "SELECT id, username, role, password_hash FROM users WHERE username = ?",
        )
        .bind(username.trim())
        .fetch_optional(&self.config_pool)
        .await?;

        let Some((id, db_username, role, password_hash)) = row else {
            return Ok(None);
        };

        if !verify_password(password, &password_hash) {
            return Ok(None);
        }

        Ok(Some(AuthUser {
            id,
            username: db_username,
            role: role.trim().to_ascii_lowercase(),
        }))
    }

    /// Erstellt eine neue Session für `user_id` und liefert das ungeshashten Cookie-Token zurück.
    pub async fn create_session(&self, user_id: i64) -> Result<String> {
        let raw_token = generate_raw_session_token();
        let token_hash = hash_session_token(&raw_token);
        let now_ms = Utc::now().timestamp_millis();
        let expires_at_ms = now_ms + SESSION_TTL_MS;

        sqlx::query(
            "INSERT INTO sessions (token_hash, user_id, expires_at_ms, created_at_ms)
             VALUES (?, ?, ?, ?)",
        )
        .bind(token_hash)
        .bind(user_id)
        .bind(expires_at_ms)
        .bind(now_ms)
        .execute(&self.config_pool)
        .await?;

        Ok(raw_token)
    }

    /// Validiert ein rohes Session-Token aus dem Cookie und liefert den zugehörigen Benutzer.
    pub async fn validate_session(&self, raw_token: &str) -> Result<Option<AuthUser>> {
        let token_hash = hash_session_token(raw_token);
        let now_ms = Utc::now().timestamp_millis();

        let user = sqlx::query_as::<_, AuthUser>(
            "SELECT u.id, u.username, u.role
             FROM sessions s
             INNER JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = ? AND s.expires_at_ms > ?",
        )
        .bind(&token_hash)
        .bind(now_ms)
        .fetch_optional(&self.config_pool)
        .await?
        .map(|mut u| {
            u.role = u.role.trim().to_ascii_lowercase();
            u
        });

        if user.is_none() {
            let _ = sqlx::query("DELETE FROM sessions WHERE token_hash = ? AND expires_at_ms <= ?")
                .bind(&token_hash)
                .bind(now_ms)
                .execute(&self.config_pool)
                .await;
        }

        Ok(user)
    }

    /// Entfernt eine einzelne Session anhand ihres rohen Tokens (Logout).
    pub async fn delete_session(&self, raw_token: &str) -> Result<()> {
        let token_hash = hash_session_token(raw_token);
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
            .bind(token_hash)
            .execute(&self.config_pool)
            .await?;
        Ok(())
    }

    /// Bereinigt abgelaufene Sessions aus der Datenbank.
    pub async fn cleanup_expired_sessions(&self) -> Result<u64> {
        let now_ms = Utc::now().timestamp_millis();
        let res = sqlx::query("DELETE FROM sessions WHERE expires_at_ms <= ?")
            .bind(now_ms)
            .execute(&self.config_pool)
            .await?;
        Ok(res.rows_affected())
    }

    /// Listet alle angelegten Benutzer ohne Passwort-Hashes auf.
    pub async fn list_users(&self) -> Result<Vec<UserSummary>> {
        let users = sqlx::query_as::<_, UserSummary>(
            "SELECT id, username, role, created_at_ms FROM users ORDER BY id ASC",
        )
        .fetch_all(&self.config_pool)
        .await?;
        Ok(users)
    }

    /// Ändert das Passwort eines Benutzers nach Prüfung des bisherigen Passworts
    /// und invalidiert anschließend alle aktiven Sessions dieses Benutzers.
    pub async fn change_user_password(
        &self,
        user_id: i64,
        current_password: &str,
        new_password: &str,
    ) -> Result<bool> {
        if new_password.len() < 8 {
            return Err(anyhow!(
                "Das neue Passwort muss mindestens 8 Zeichen lang sein."
            ));
        }

        let existing_hash: Option<String> =
            sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?")
                .bind(user_id)
                .fetch_optional(&self.config_pool)
                .await?;

        let Some(hash) = existing_hash else {
            return Ok(false);
        };

        if !verify_password(current_password, &hash) {
            return Ok(false);
        }

        let new_hash = hash_password(new_password)?;
        let mut tx = self.config_pool.begin().await?;

        sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?")
            .bind(new_hash)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;

        sqlx::query("DELETE FROM sessions WHERE user_id = ?")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;
        Ok(true)
    }

    /// Löscht einen Benutzer (Sessions werden via `ON DELETE CASCADE` mitgelöscht).
    pub async fn delete_user(&self, user_id: i64) -> Result<bool> {
        let res = sqlx::query("DELETE FROM users WHERE id = ?")
            .bind(user_id)
            .execute(&self.config_pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::required_admin_credential;

    #[test]
    fn initial_admin_credentials_must_be_present_and_nonempty() {
        assert!(required_admin_credential(
            "LOGGER_ADMIN_USER",
            Err(std::env::VarError::NotPresent)
        )
        .is_err());
        assert!(required_admin_credential("LOGGER_ADMIN_PASS", Ok("  ".to_string())).is_err());
        assert_eq!(
            required_admin_credential("LOGGER_ADMIN_USER", Ok("operator-admin".to_string()))
                .unwrap(),
            "operator-admin"
        );
    }
}
