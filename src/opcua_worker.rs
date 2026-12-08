use crate::{
    db::DatabaseManager,
    models::{DataPoint, PlcConfig, TagConfig, TypedValue},
    notifications::{NotificationKind, NotificationStore},
};
use anyhow::{anyhow, Result};
use chrono::Utc;
use opcua_client::{
    Client, ClientBuilder, ClientEndpoint, ClientUserToken, DataChangeCallback, MonitoredItem,
    Session,
};
use opcua_types::{
    AttributeId, DataValue, MonitoredItemCreateRequest, MonitoringMode, MonitoringParameters,
    NodeId, TimestampsToReturn, Variant,
};
use std::{path::PathBuf, str::FromStr, sync::Arc, time::Duration};
use tokio::{
    sync::{mpsc, watch},
    task::JoinHandle,
    time::sleep,
};
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn};

/// Entprellzeit bei Konfigurationsänderungen, um Mehrfach-Reloads zu bündeln.
const DEBOUNCE_DURATION: Duration = Duration::from_millis(200);
/// Minimales Abtastintervall in Millisekunden.
const MIN_SAMPLING_MS: i64 = 10;
/// Maximales Publishing-Intervall für OPC-UA-Subscriptions in Millisekunden.
const MAX_PUBLISHING_MS: u64 = 250;
/// Standard-PKI-Verzeichnis für Client- und Server-Zertifikate.
const PKI_DIR: &str = "./pki";
/// Maximale Wartezeit beim Einsammeln laufender Worker-Tasks.
const WORKER_DRAIN_TIMEOUT: Duration = Duration::from_secs(5);

/// Verwaltet OPC-UA-Clients und deren Subscriptions für konfigurierte SPSen.
pub struct OpcUaWorker;

impl OpcUaWorker {
    /// Startet den Supervisor, der bei Konfigurationsänderungen Worker entprellt neu startet
    /// und bei `cancel_token.cancelled()` alle Worker geordnet herunterfährt.
    pub async fn run_supervisor(
        db: Arc<DatabaseManager>,
        notifications: Arc<NotificationStore>,
        tx: mpsc::Sender<DataPoint>,
        mut reload_rx: watch::Receiver<u64>,
        cancel_token: CancellationToken,
    ) {
        let mut active_handles: Vec<JoinHandle<()>> = Vec::new();
        let mut generation_token = cancel_token.child_token();

        Self::reload_all_plcs(
            &db,
            &notifications,
            &tx,
            generation_token.clone(),
            &mut active_handles,
        )
        .await;

        loop {
            tokio::select! {
                _ = cancel_token.cancelled() => {
                    info!("Shutdown-Signal empfangen; OPC-UA Supervisor stoppt alle Worker.");
                    generation_token.cancel();
                    Self::drain_handles(&mut active_handles).await;
                    break;
                }
                changed = reload_rx.changed() => {
                    if changed.is_err() {
                        info!("Reload-Channel geschlossen; OPC-UA Supervisor beendet sich.");
                        generation_token.cancel();
                        Self::drain_handles(&mut active_handles).await;
                        break;
                    }

                    if !Self::wait_for_debounce(&mut reload_rx, &cancel_token).await {
                        info!("OPC-UA Supervisor wird beendet.");
                        generation_token.cancel();
                        Self::drain_handles(&mut active_handles).await;
                        return;
                    }

                    let generation = *reload_rx.borrow();
                    info!("Entprellter Konfigurations-Reload (Generation {generation}) wird ausgeführt.");
                    generation_token.cancel();
                    Self::drain_handles(&mut active_handles).await;

                    generation_token = cancel_token.child_token();
                    Self::reload_all_plcs(
                        &db,
                        &notifications,
                        &tx,
                        generation_token.clone(),
                        &mut active_handles,
                    )
                    .await;
                }
            }
        }
    }

    /// Wartet nach einem Reload-Signal `DEBOUNCE_DURATION` ab und setzt den Timer bei Folgeänderungen zurück.
    /// Gibt `false` zurück, wenn der `watch`-Channel geschlossen oder `cancel_token` ausgelöst wurde.
    async fn wait_for_debounce(
        reload_rx: &mut watch::Receiver<u64>,
        cancel_token: &CancellationToken,
    ) -> bool {
        let debounce_sleep = sleep(DEBOUNCE_DURATION);
        tokio::pin!(debounce_sleep);

        loop {
            tokio::select! {
                _ = cancel_token.cancelled() => return false,
                _ = &mut debounce_sleep => return true,
                res = reload_rx.changed() => {
                    if res.is_err() {
                        return false;
                    }
                    debounce_sleep
                        .as_mut()
                        .reset(tokio::time::Instant::now() + DEBOUNCE_DURATION);
                }
            }
        }
    }

    /// Wartet geordnet auf das Beenden aller aktuell laufenden OPC-UA-Worker-Tasks.
    async fn drain_handles(handles: &mut Vec<JoinHandle<()>>) {
        let pending: Vec<JoinHandle<()>> = std::mem::take(handles);
        if pending.is_empty() {
            return;
        }

        let _ = tokio::time::timeout(WORKER_DRAIN_TIMEOUT, async {
            for handle in pending {
                let _ = handle.await;
            }
        })
        .await;
    }

    /// Lädt alle SPSen und Tags neu und startet für jede SPS mit Tags einen Worker.
    async fn reload_all_plcs(
        db: &Arc<DatabaseManager>,
        notifications: &Arc<NotificationStore>,
        tx: &mpsc::Sender<DataPoint>,
        worker_token: CancellationToken,
        handles: &mut Vec<JoinHandle<()>>,
    ) {
        let plcs = match db.get_all_plcs().await {
            Ok(list) => list,
            Err(err) => {
                error!("Konnte SPS-Konfiguration beim Reload nicht laden: {err:?}");
                return;
            }
        };

        for plc in plcs {
            if worker_token.is_cancelled() {
                break;
            }

            let tags = match db.get_subscribable_tags_for_plc(plc.id).await {
                Ok(t) => t,
                Err(err) => {
                    error!("Konnte Tags für SPS '{}' nicht laden: {err:?}", plc.name);
                    continue;
                }
            };

            if let Some(handle) = Self::spawn_plc_client(
                plc,
                tags,
                notifications.clone(),
                tx.clone(),
                worker_token.clone(),
            ) {
                handles.push(handle);
            }
        }
    }

    /// Startet einen asynchronen Worker-Task für eine SPS, sofern Tags vorhanden sind.
    pub fn spawn_plc_client(
        config: PlcConfig,
        tags: Vec<TagConfig>,
        notifications: Arc<NotificationStore>,
        tx: mpsc::Sender<DataPoint>,
        cancel_token: CancellationToken,
    ) -> Option<JoinHandle<()>> {
        if tags.is_empty() {
            info!("Keine Tags für SPS '{}' konfiguriert.", config.name);
            return None;
        }

        let plc_name = config.name.clone();
        Some(tokio::spawn(async move {
            if let Err(err) =
                Self::run_session_loop(config, tags, notifications, tx, cancel_token).await
            {
                error!(
                    "OPC-UA Worker für SPS '{}' beendet mit Fehler: {err:?}",
                    plc_name
                );
            }
        }))
    }

    /// Prüft, ob im PKI-Verzeichnis bereits ein eigenes Client-Zertifikat vorhanden ist.
    fn has_existing_client_cert(pki_dir: &PathBuf) -> bool {
        pki_dir.join("own/cert.der").exists() || pki_dir.join("cert.der").exists()
    }

    /// Prüft, ob im PKI-Verzeichnis nun ein eigenes Client-Zertifikat vorliegt.
    fn has_generated_client_cert(pki_dir: &PathBuf) -> bool {
        Self::has_existing_client_cert(pki_dir)
    }

    /// Heuristik zur Erkennung zertifikatsbezogener Verbindungsfehler aus der Fehlermeldung.
    fn is_certificate_error(err_text: &str) -> bool {
        let lower = err_text.to_ascii_lowercase();
        [
            "certificate",
            "cert",
            "trust",
            "untrusted",
            "securitycheck",
            "badcertificate",
            "pki",
            "identity",
        ]
        .iter()
        .any(|needle| lower.contains(needle))
    }

    /// Verbindet den OPC-UA-Client, richtet die Subscription ein und überwacht den Event-Loop.
    async fn run_session_loop(
        config: PlcConfig,
        tags: Vec<TagConfig>,
        notifications: Arc<NotificationStore>,
        tx: mpsc::Sender<DataPoint>,
        cancel_token: CancellationToken,
    ) -> Result<()> {
        if cancel_token.is_cancelled() {
            return Ok(());
        }

        let endpoint_id = format!("plc_{}", config.id);
        let pki_dir = PathBuf::from(PKI_DIR);
        let existed_before = Self::has_existing_client_cert(&pki_dir);

        let mut client = Self::build_client(&config, &endpoint_id, &pki_dir)?;

        if !existed_before && Self::has_generated_client_cert(&pki_dir) {
            notifications
                .push(
                    Some(config.id),
                    Some(config.name.clone()),
                    NotificationKind::CertificateGenerated,
                    "Eigenes OPC-UA-Client-Zertifikat erstellt",
                    format!(
                        "Für die Verbindung zu '{}' ({}) wurde ein eigenes Client-Zertifikat im Verzeichnis '{}' erzeugt.",
                        config.name,
                        config.endpoint_url,
                        pki_dir.display()
                    ),
                    "Prüfen Sie bei Bedarf, ob das Client-Zertifikat auf der SPS/dem OPC-UA-Server als vertrauenswürdig freigegeben werden muss.",
                )
                .await;
        }

        let conn_result = tokio::select! {
            _ = cancel_token.cancelled() => {
                info!("Abbruch vor Verbindungsaufbau zu SPS '{}'.", config.name);
                return Ok(());
            }
            res = client.connect_to_endpoint_id(&endpoint_id) => res,
        };

        let (session, event_loop) = match conn_result {
            Ok(conn) => conn,
            Err(e) => {
                let err_detail = format!("{e:?}");
                if Self::is_certificate_error(&err_detail) {
                    notifications
                        .push(
                            Some(config.id),
                            Some(config.name.clone()),
                            NotificationKind::CertificateRejected,
                            format!("Zertifikatsproblem bei SPS '{}'", config.name),
                            format!(
                                "Der Server '{}' verweigerte die Verbindung ({}). Fehlerdetails: {err_detail}",
                                config.endpoint_url, config.name
                            ),
                            format!(
                                "Prüfen Sie abgelehnte oder neue Zertifikate in '{}', geben Sie das Zertifikat im Trust-Store frei und lösen Sie danach einen Reload aus.",
                                pki_dir.display()
                            ),
                        )
                        .await;
                }
                return Err(anyhow!(
                    "Verbindung zu '{}' fehlgeschlagen: {e:?}",
                    config.endpoint_url
                ));
            }
        };

        let mut event_loop_handle = event_loop.spawn();

        tokio::select! {
            _ = cancel_token.cancelled() => {
                info!("Abbruch während Verbindungsaufbau zu SPS '{}'.", config.name);
                event_loop_handle.abort();
                return Ok(());
            }
            _ = session.wait_for_connection() => {}
        }

        Self::setup_subscription_and_items(&session, &tags, tx).await?;

        info!(
            "Sichere OPC-UA Subscription für SPS '{}' aktiv.",
            config.name
        );

        tokio::select! {
            _ = cancel_token.cancelled() => {
                info!("OPC-UA Worker für SPS '{}' wird nach Shutdown-Signal beendet.", config.name);
                event_loop_handle.abort();
                let _ = event_loop_handle.await;
            }
            res = &mut event_loop_handle => {
                res.map_err(|e| anyhow!("Event-Loop abgebrochen: {e:?}"))?;
            }
        }

        Ok(())
    }

    /// Erstellt bei Bedarf ein `ClientUserToken` entweder für Benutzerzertifikat
    /// oder für Benutzername/Passwort (nie beides gleichzeitig).
    fn build_user_token(config: &PlcConfig) -> Option<(String, ClientUserToken)> {
        let token_id = format!("user_{}", config.id);

        let cert_path = config
            .user_cert_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let key_path = config
            .user_private_key_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        if let (Some(cert), Some(key)) = (cert_path, key_path) {
            let user = config
                .username
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("cert_user")
                .to_string();

            return Some((
                token_id,
                ClientUserToken {
                    user,
                    password: None,
                    cert_path: Some(cert.to_string()),
                    private_key_path: Some(key.to_string()),
                },
            ));
        }

        match (&config.username, &config.password) {
            (Some(user), Some(pass)) if !user.trim().is_empty() => Some((
                token_id,
                ClientUserToken {
                    user: user.trim().to_string(),
                    password: Some(pass.clone()),
                    cert_path: None,
                    private_key_path: None,
                },
            )),
            _ => None,
        }
    }

    /// Baut einen konfigurierten OPC-UA-`Client` für die angegebene SPS auf.
    fn build_client(config: &PlcConfig, endpoint_id: &str, pki_dir: &PathBuf) -> Result<Client> {
        let user_token = Self::build_user_token(config);
        let user_token_id = user_token
            .as_ref()
            .map(|(id, _)| id.clone())
            .unwrap_or_else(|| "ANONYMOUS".to_string());

        let endpoint = ClientEndpoint {
            url: config.endpoint_url.clone(),
            security_policy: config.security_policy.clone(),
            security_mode: config.message_mode.clone(),
            user_token_id,
        };

        let mut builder = ClientBuilder::new()
            .application_name("RustS7Logger")
            .application_uri("urn:RustS7Logger")
            .pki_dir(pki_dir.clone())
            .create_sample_keypair(true)
            .trust_server_certs(true)
            .session_retry_limit(5)
            .endpoints(vec![(endpoint_id.to_string(), endpoint)])
            .default_endpoint(endpoint_id);

        if let Some((token_id, token)) = user_token {
            builder = builder.user_token(token_id, token);
        }

        builder.client().map_err(|e| {
            anyhow!(
                "ClientBuilder konnte Client für '{}' nicht erstellen: {e:?}",
                config.name
            )
        })
    }

    /// Berechnet das Publishing-Intervall anhand des kleinsten Sampling-Intervalls aller Tags.
    fn calculate_publishing_interval(tags: &[TagConfig]) -> Duration {
        let min_sampling_ms = tags
            .iter()
            .map(|t| t.sampling_interval_ms.max(MIN_SAMPLING_MS) as u64)
            .min()
            .unwrap_or(MAX_PUBLISHING_MS);

        Duration::from_millis(min_sampling_ms.min(MAX_PUBLISHING_MS))
    }

    /// Erzeugt den `DataChangeCallback`, der eingehende Messwerte in den Batch-Channel sendet.
    fn create_data_change_callback(tx: mpsc::Sender<DataPoint>) -> DataChangeCallback {
        DataChangeCallback::new(move |data_value: DataValue, item: &MonitoredItem| {
            let tag_id = item.client_handle() as i64;
            if let Some(dp) = Self::extract_numeric_point(tag_id, &data_value) {
                if let Err(mpsc::error::TrySendError::Full(_)) = tx.try_send(dp) {
                    warn!(
                        "Batch-Channel voll: Messwert für tag_id={} verworfen.",
                        tag_id
                    );
                }
            }
        })
    }

    /// Legt eine OPC-UA-Subscription an und registriert alle gültigen Monitored Items.
    async fn setup_subscription_and_items(
        session: &Arc<Session>,
        tags: &[TagConfig],
        tx: mpsc::Sender<DataPoint>,
    ) -> Result<()> {
        let publishing_interval = Self::calculate_publishing_interval(tags);
        let callback = Self::create_data_change_callback(tx);

        let subscription_id = session
            .create_subscription(publishing_interval, 10, 30, 0, 0, true, callback)
            .await
            .map_err(|e| anyhow!("Subscription konnte nicht erstellt werden: {e:?}"))?;

        let requests = Self::build_monitored_item_requests(tags);
        if requests.is_empty() {
            return Err(anyhow!(
                "Keine gültigen NodeIds in der Tag-Konfiguration gefunden"
            ));
        }

        session
            .create_monitored_items(subscription_id, TimestampsToReturn::Both, requests)
            .await
            .map_err(|e| anyhow!("Monitored Items konnten nicht registriert werden: {e:?}"))?;

        Ok(())
    }

    /// Wandelt einen einzelnen `TagConfig`-Eintrag in einen `MonitoredItemCreateRequest` um.
    fn build_single_monitored_item_request(tag: &TagConfig) -> Option<MonitoredItemCreateRequest> {
        match NodeId::from_str(&tag.node_id) {
            Ok(node_id) => {
                let mut req = MonitoredItemCreateRequest::new(
                    node_id.into(),
                    MonitoringMode::Reporting,
                    MonitoringParameters {
                        client_handle: tag.id as u32,
                        sampling_interval: tag.sampling_interval_ms.max(MIN_SAMPLING_MS) as f64,
                        filter: Default::default(),
                        queue_size: 10,
                        discard_oldest: true,
                    },
                );
                req.item_to_monitor.attribute_id = AttributeId::Value as u32;
                Some(req)
            }
            Err(err) => {
                warn!(
                    "Ungültige NodeId '{}' für Tag '{}': {err:?}",
                    tag.node_id, tag.name
                );
                None
            }
        }
    }

    /// Erstellt alle gültigen `MonitoredItemCreateRequest`s für eine Tag-Liste.
    fn build_monitored_item_requests(tags: &[TagConfig]) -> Vec<MonitoredItemCreateRequest> {
        tags.iter()
            .filter_map(Self::build_single_monitored_item_request)
            .collect()
    }

    /// Extrahiert Zeitstempel und numerischen Wert aus einem OPC-UA-`DataValue`.
    fn extract_numeric_point(tag_id: i64, data_value: &DataValue) -> Option<DataPoint> {
        let fallback_ms = Utc::now().timestamp_millis();
        let timestamp_ms = data_value
            .source_timestamp
            .as_ref()
            .map(|dt| dt.as_chrono().timestamp_millis())
            .unwrap_or(fallback_ms);

        let variant = data_value.value.as_ref()?;
        let value = Self::variant_to_f64(variant)?;

        Some(DataPoint {
            tag_id,
            timestamp_ms,
            value: TypedValue::Real(value),
        })
    }

    /// Konvertiert unterstützte OPC-UA-`Variant`-Typen in `f64`.
    fn variant_to_f64(variant: &Variant) -> Option<f64> {
        match variant {
            Variant::Boolean(b) => Some(if *b { 1.0 } else { 0.0 }),
            Variant::SByte(v) => Some(*v as f64),
            Variant::Byte(v) => Some(*v as f64),
            Variant::Int16(v) => Some(*v as f64),
            Variant::UInt16(v) => Some(*v as f64),
            Variant::Int32(v) => Some(*v as f64),
            Variant::UInt32(v) => Some(*v as f64),
            Variant::Int64(v) => Some(*v as f64),
            Variant::UInt64(v) => Some(*v as f64),
            Variant::Float(v) => Some(*v as f64),
            Variant::Double(v) => Some(*v),
            _ => None,
        }
    }

    /// Durchsucht den OPC-UA-Adressraum einer SPS ab `start_node_id` (Standard: `Objects` = `i=85`).
    pub async fn browse_nodes(
        config: &PlcConfig,
        start_node_id: Option<&str>,
    ) -> Result<Vec<crate::models::BrowseNodeItem>> {
        use opcua_types::{BrowseDescription, BrowseDirection, NodeClass, ReferenceTypeId};

        let endpoint_id = format!("browse_plc_{}", config.id);
        let pki_dir = PathBuf::from(PKI_DIR);
        let mut client = Self::build_client(config, &endpoint_id, &pki_dir)?;

        let (session, event_loop) = tokio::time::timeout(
            Duration::from_secs(6),
            client.connect_to_endpoint_id(&endpoint_id),
        )
        .await
        .map_err(|_| {
            anyhow!(
                "Zeitüberschreitung beim Verbinden zu '{}'",
                config.endpoint_url
            )
        })?
        .map_err(|e| {
            anyhow!(
                "Verbindung zu '{}' fehlgeschlagen: {e:?}",
                config.endpoint_url
            )
        })?;

        let event_loop_handle = event_loop.spawn();
        session.wait_for_connection().await;

        let target_str = start_node_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("i=85");

        let target_node_id = NodeId::from_str(target_str)
            .map_err(|e| anyhow!("Ungültige NodeId '{}': {e:?}", target_str))?;

        let browse_desc = BrowseDescription {
            node_id: target_node_id.into(),
            browse_direction: BrowseDirection::Forward,
            reference_type_id: ReferenceTypeId::HierarchicalReferences.into(),
            include_subtypes: true,
            node_class_mask: 0,
            result_mask: 0x3F,
        };

        let results = session
            .browse(&[browse_desc], 0, None)
            .await
            .map_err(|e| anyhow!("OPC-UA Browse fehlgeschlagen: {e:?}"))?;

        let mut items = Vec::new();
        for r in results {
            if let Some(refs) = r.references {
                for reference in refs {
                    let child_node_id = reference.node_id.node_id.to_string();
                    let browse_name = reference.browse_name.name.to_string();
                    let display_name = {
                        let text = reference.display_name.text.to_string();
                        if text.is_empty() {
                            browse_name.clone()
                        } else {
                            text
                        }
                    };

                    let is_variable = reference.node_class == NodeClass::Variable;
                    let node_class = format!("{:?}", reference.node_class);

                    let suggested_data_type = crate::models::ValueKind::Real;

                    items.push(crate::models::BrowseNodeItem {
                        node_id: child_node_id,
                        browse_name,
                        display_name,
                        node_class,
                        is_variable,
                        suggested_data_type,
                    });
                }
            }
        }

        items.sort_by(|a, b| {
            b.is_variable.cmp(&a.is_variable).reverse().then_with(|| {
                a.display_name
                    .to_lowercase()
                    .cmp(&b.display_name.to_lowercase())
            })
        });

        event_loop_handle.abort();
        let _ = event_loop_handle.await;

        Ok(items)
    }
}
