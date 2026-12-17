use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::{broadcast, RwLock};

/// Kategorie einer System-/Worker-Meldung (z. B. für Push-Nachrichten oder UI-Hinweise).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationKind {
    /// Ein eigenes Client-Zertifikat / Keypair wurde im PKI-Verzeichnis erzeugt.
    CertificateGenerated,
    /// Der Server hat die Verbindung wegen eines Zertifikatsproblems verweigert.
    CertificateRejected,
    /// Der OPC-UA-Server ist nicht erreichbar.
    ServerUnreachable,
    /// Der Login eines Benutzers ist fehlgeschlagen (z. B. falsches Passwort).
    AuthenticationFailed,
    /// Ein Worker ist unerwartet abgestürzt.
    WorkerError,
    /// Ein konfigurierter Alarm (Priorität 1 oder 2) ist von `false` auf `true` gewechselt.
    AlarmTriggered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageSeverity {
    Info,
    Warning,
    Error,
    Alarm,
}

/// Strukturierte Meldung für den Benutzer (z. B. zum Zertifikataustausch).
#[derive(Debug, Clone, Serialize)]
pub struct SystemNotification {
    /// Eindeutige laufende ID der Meldung.
    pub id: u64,
    /// Zeitstempel in Millisekunden (UTC).
    pub timestamp_ms: i64,
    /// Betroffene SPS-ID, falls vorhanden.
    pub plc_id: Option<i64>,
    /// Betroffener SPS-Name, falls vorhanden.
    pub plc_name: Option<String>,
    /// Art der Meldung.
    pub kind: NotificationKind,
    /// Schweregrad der Meldung.
    pub severity: MessageSeverity,
    /// Kurzfassung für Push-Benachrichtigungen.
    pub title: String,
    /// Detaillierte Beschreibung inklusive Hilfestellung zum Zertifikataustausch.
    pub message: String,
    /// Konkrete Handlungsempfehlung für den Benutzer.
    pub action_hint: String,
}

const MAX_STORED_NOTIFICATIONS: usize = 100;

/// Verwaltet Systemmeldungen für Abruf über REST oder Echtzeit-Push (SSE/WebSocket).
pub struct NotificationStore {
    next_id: AtomicU64,
    items: RwLock<VecDeque<SystemNotification>>,
    sender: broadcast::Sender<SystemNotification>,
}

impl NotificationStore {
    /// Erstellt einen neuen `NotificationStore`.
    pub fn new() -> Self {
        let (sender, _) = broadcast::channel(64);
        Self {
            next_id: AtomicU64::new(1),
            items: RwLock::new(VecDeque::with_capacity(MAX_STORED_NOTIFICATIONS)),
            sender,
        }
    }

    /// Speichert eine neue Meldung und verteilt sie an aktive Subscriber.
    pub async fn push(
        &self,
        plc_id: Option<i64>,
        plc_name: Option<String>,
        kind: NotificationKind,
        severity: MessageSeverity,
        title: impl Into<String>,
        message: impl Into<String>,
        action_hint: impl Into<String>,
    ) -> SystemNotification {
        let notification = SystemNotification {
            id: self.next_id.fetch_add(1, Ordering::Relaxed),
            timestamp_ms: chrono::Utc::now().timestamp_millis(),
            plc_id,
            plc_name,
            kind,
            severity,
            title: title.into(),
            message: message.into(),
            action_hint: action_hint.into(),
        };

        let mut guard = self.items.write().await;
        if guard.len() >= MAX_STORED_NOTIFICATIONS {
            guard.pop_front();
        }
        guard.push_back(notification.clone());
        drop(guard);

        let _ = self.sender.send(notification.clone());
        notification
    }

    /// Liefert alle gespeicherten Meldungen in chronologischer Reihenfolge.
    pub async fn list(&self) -> Vec<SystemNotification> {
        self.items.read().await.iter().cloned().collect()
    }

    /// Erzeugt einen Receiver für Echtzeit-Push-Events.
    pub fn subscribe(&self) -> broadcast::Receiver<SystemNotification> {
        self.sender.subscribe()
    }
}
