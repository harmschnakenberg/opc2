use super::{DatabaseManager, TagFilterState, DEFAULT_DEADBAND};
use crate::models::{
    AlarmEventLogEntry, DataPoint, LogCategory, SetpointChangeLogEntry, TagConfig,
};
use crate::notifications::{MessageSeverity, NotificationKind, NotificationStore};
use anyhow::{Context, Result};
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

const BUFFER_CAPACITY: usize = 2000;
const FLUSH_THRESHOLD: usize = 1000;
const FLUSH_INTERVAL_MS: u64 = 500;
const WRITE_RETRY_BASE_MS: u64 = 500;
const WRITE_RETRY_MAX_MS: u64 = 30_000;
const SHUTDOWN_FLUSH_TIMEOUT_SECS: u64 = 3;

struct PendingWriteBatch {
    measurements_by_date: HashMap<NaiveDate, Vec<(i64, i64, f64)>>,
    alarm_event_by_date: HashMap<NaiveDate, Vec<AlarmEventLogEntry>>,
    setpoint_change_by_date: HashMap<NaiveDate, Vec<SetpointChangeLogEntry>>,
    retry_attempts: u32,
    next_retry_at: Instant,
}

impl PendingWriteBatch {
    fn is_empty(&self) -> bool {
        self.measurements_by_date.is_empty()
            && self.alarm_event_by_date.is_empty()
            && self.setpoint_change_by_date.is_empty()
    }

    fn row_count(&self) -> usize {
        self.measurements_by_date
            .values()
            .map(Vec::len)
            .sum::<usize>()
            + self
                .alarm_event_by_date
                .values()
                .map(Vec::len)
                .sum::<usize>()
            + self
                .setpoint_change_by_date
                .values()
                .map(Vec::len)
                .sum::<usize>()
    }
}

/// Merkt sich pro Sollwert-Tag eine kürzlich über die UI vorgenommene Änderung,
/// damit der nachfolgende OPC-UA-Echo-Wert mit dem eingeloggten Benutzer verknüpft werden kann.
#[derive(Debug, Clone)]
pub struct PendingUiSetpointWrite {
    pub username: String,
    pub target_value: f64,
    pub expires_at_ms: i64,
}

impl DatabaseManager {
    fn sanitize_deadband(value: f64) -> f64 {
        if value.is_finite() && value >= 0.0 {
            value
        } else {
            DEFAULT_DEADBAND
        }
    }

    async fn get_tag_write_rules(&self) -> Result<HashMap<i64, (f64, bool)>> {
        let rows =
            sqlx::query_as::<_, (i64, f64, bool)>("SELECT id, deadband, log_enabled FROM tags")
                .fetch_all(&self.config_pool)
                .await
                .context("Schreibregeln für Tags konnten nicht geladen werden")?;

        Ok(rows
            .into_iter()
            .map(|(id, db_val, log_enabled)| (id, (Self::sanitize_deadband(db_val), log_enabled)))
            .collect())
    }

    async fn load_tags_map(&self) -> Result<HashMap<i64, TagConfig>> {
        Ok(sqlx::query_as::<_, TagConfig>("SELECT * FROM tags")
            .fetch_all(&self.config_pool)
            .await
            .context("Tag-Konfigurationen konnten nicht geladen werden")?
            .into_iter()
            .map(|t| (t.id, t))
            .collect())
    }

    async fn load_setpoint_tag_ids(&self) -> Result<HashSet<i64>> {
        Ok(
            sqlx::query_scalar::<_, i64>("SELECT DISTINCT setpoint_tag_id FROM setpoint_items")
                .fetch_all(&self.config_pool)
                .await
                .context("Sollwert-Tag-IDs konnten nicht geladen werden")?
                .into_iter()
                .collect(),
        )
    }

    /// Registriert eine UI-Sollwertänderung, damit ein eingehender Wertwechsel den Benutzer erfasst.
    pub async fn record_pending_ui_setpoint_write(
        &self,
        tag_id: i64,
        username: String,
        target_value: f64,
    ) {
        let now_ms = Utc::now().timestamp_millis();
        let mut guard = self.pending_ui_writes.write().await;
        guard.retain(|_, v| v.expires_at_ms > now_ms);
        guard.insert(
            tag_id,
            PendingUiSetpointWrite {
                username,
                target_value,
                expires_at_ms: now_ms + 10_000,
            },
        );
    }

    // /// Schreibt einen Sollwertänderungs-Eintrag direkt in die jeweilige Tagesdatenbank.
    // pub async fn append_setpoint_change_log(&self, entry: SetpointChangeLogEntry) -> Result<()> {
    //     let date = DateTime::from_timestamp_millis(entry.timestamp_ms)
    //         .unwrap_or_else(Utc::now)
    //         .date_naive();
    //     let pool = self.get_daily_pool(date).await?;
    //     self.write_setpoint_change_logs_to_pool(&pool, &[entry])
    //         .await
    // }

    /// Schreibt einen Alarm-/Ereignis-Eintrag (z. B. Quittierung `'ack'`) direkt in die Tagesdatenbank.
    pub async fn append_alarm_event_log(&self, entry: AlarmEventLogEntry) -> Result<()> {
        let date = DateTime::from_timestamp_millis(entry.timestamp_ms)
            .unwrap_or_else(Utc::now)
            .date_naive();
        let pool = self.get_daily_pool(date).await?;
        self.write_alarm_event_logs_to_pool(&pool, &[entry]).await
    }

    /// Aktualisiert `live_values`, wertet Alarm-/Ereignis-Flanken sowie Sollwertänderungen aus
    /// und filtert Messwerte nach Deadband.
    async fn process_buffer(
        &self,
        buffer: &mut Vec<DataPoint>,
        rules: &HashMap<i64, (f64, bool)>,
        tags_map: &HashMap<i64, TagConfig>,
        setpoint_tag_ids: &HashSet<i64>,
        notifications: Option<&Arc<NotificationStore>>,
    ) -> (
        HashMap<NaiveDate, Vec<(i64, i64, f64)>>,
        HashMap<NaiveDate, Vec<AlarmEventLogEntry>>,
        HashMap<NaiveDate, Vec<SetpointChangeLogEntry>>,
    ) {
        let mut measurements_by_date: HashMap<NaiveDate, Vec<(i64, i64, f64)>> = HashMap::new();
        let mut alarm_event_by_date: HashMap<NaiveDate, Vec<AlarmEventLogEntry>> = HashMap::new();
        let mut sp_logs_by_date: HashMap<NaiveDate, Vec<SetpointChangeLogEntry>> = HashMap::new();

        let mut states = self.tag_states.write().await;
        let mut live = self.live_values.write().await;
        let mut alarm_armed = self.alarm_armed_states.write().await;
        let mut pending_ui = self.pending_ui_writes.write().await;

        for dp in buffer.drain(..) {
            let new_val = dp.value.as_f64();
            let prev_live_val = live.get(&dp.tag_id).map(|l| l.value);

            live.insert(
                dp.tag_id,
                crate::models::LiveTagValue {
                    tag_id: dp.tag_id,
                    timestamp_ms: dp.timestamp_ms,
                    value: new_val,
                },
            );

            let Some(dt) = DateTime::from_timestamp_millis(dp.timestamp_ms) else {
                continue;
            };
            let date = dt.date_naive();

            if let Some(tag) = tags_map.get(&dp.tag_id) {
                let bool_new = new_val != 0.0;
                let bool_prev = prev_live_val.map(|v| v != 0.0);

                match tag.log_category {
                    LogCategory::AlarmP1 | LogCategory::AlarmP2 => {
                        let cat_str = tag.log_category.as_db_str().to_string();
                        let armed = alarm_armed.entry(tag.id).or_insert_with(|| {
                            // Wenn beim Start bereits `true` ansteht, direkt als aktiv/ausgelöst markieren
                            !bool_new
                        });

                        if bool_new {
                            if *armed && bool_prev != Some(true) {
                                *armed = false;
                                alarm_event_by_date.entry(date).or_default().push(
                                    AlarmEventLogEntry {
                                        id: 0,
                                        timestamp_ms: dp.timestamp_ms,
                                        tag_id: tag.id,
                                        tag_name: tag.name.clone(),
                                        category: cat_str.clone(),
                                        event_type: "came".to_string(),
                                        username: None,
                                        message: format!("{}", tag.log_category),
                                    },
                                );

                                if let Some(store) = notifications {
                                    let severity = if tag.log_category == LogCategory::AlarmP1
                                        || tag.log_category == LogCategory::AlarmP2
                                    {
                                        MessageSeverity::Alarm
                                    } else {
                                        MessageSeverity::Warning
                                    };
                                    let title = format!("{}", tag.log_category);
                                    let _ = store
                                        .push(
                                            Some(tag.plc_id),
                                            None,
                                            NotificationKind::AlarmTriggered,
                                            severity,
                                            title,
                                            format!("'{}'", tag.name),
                                            format!("NodeId {}", tag.node_id),
                                        )
                                        .await;
                                }
                            }
                        } else {
                            // Wert ist false: Alarm darf beim nächsten false->true wieder neu auslösen
                            if !*armed || bool_prev == Some(true) {
                                *armed = true;
                                if bool_prev == Some(true) {
                                    alarm_event_by_date.entry(date).or_default().push(
                                        AlarmEventLogEntry {
                                            id: 0,
                                            timestamp_ms: dp.timestamp_ms,
                                            tag_id: tag.id,
                                            tag_name: tag.name.clone(),
                                            category: cat_str,
                                            event_type: "went".to_string(),
                                            username: None,
                                            message: format!("'{}' gegangen", tag.name),
                                        },
                                    );
                                }
                            }
                        }
                    }
                    LogCategory::Event => {
                        if bool_new && bool_prev == Some(false) {
                            alarm_event_by_date
                                .entry(date)
                                .or_default()
                                .push(AlarmEventLogEntry {
                                    id: 0,
                                    timestamp_ms: dp.timestamp_ms,
                                    tag_id: tag.id,
                                    tag_name: tag.name.clone(),
                                    category: LogCategory::Event.as_db_str().to_string(),
                                    event_type: "event".to_string(),
                                    username: None,
                                    message: format!("'{}' ausgelöst", tag.name),
                                });
                        }
                    }
                    LogCategory::None => {}
                }

                // Sollwertänderungen protokollieren (aus UI oder direkt aus SPS)
                if setpoint_tag_ids.contains(&tag.id) {
                    let changed = match prev_live_val {
                        Some(old_v) => (new_val - old_v).abs() > f64::EPSILON,
                        None => false,
                    };
                    if changed {
                        let ui_match = pending_ui
                            .get(&tag.id)
                            .filter(|p| {
                                p.expires_at_ms > dp.timestamp_ms
                                    && (p.target_value - new_val).abs() < 1e-6
                            })
                            .cloned();
                        if ui_match.is_some() {
                            pending_ui.remove(&tag.id);
                        }

                        sp_logs_by_date
                            .entry(date)
                            .or_default()
                            .push(SetpointChangeLogEntry {
                                id: 0,
                                timestamp_ms: dp.timestamp_ms,
                                tag_id: tag.id,
                                tag_name: tag.name.clone(),
                                old_value: prev_live_val,
                                new_value: new_val,
                                unit: tag.unit.clone(),
                                username: ui_match.as_ref().map(|u| u.username.clone()),
                                source: if ui_match.is_some() {
                                    "ui".to_string()
                                } else {
                                    "plc".to_string()
                                },
                            });
                    }
                }
            }

            let (threshold, log_enabled) = rules
                .get(&dp.tag_id)
                .copied()
                .unwrap_or((DEFAULT_DEADBAND, true));

            if !log_enabled {
                continue;
            }

            match states.get_mut(&dp.tag_id) {
                None => {
                    states.insert(
                        dp.tag_id,
                        TagFilterState {
                            last_written_val: new_val,
                            last_seen_val: new_val,
                        },
                    );
                    measurements_by_date.entry(date).or_default().push((
                        dp.tag_id,
                        dp.timestamp_ms,
                        new_val,
                    ));
                }
                Some(state) => {
                    state.last_seen_val = new_val;
                    if (new_val - state.last_written_val).abs() >= threshold {
                        state.last_written_val = new_val;
                        measurements_by_date.entry(date).or_default().push((
                            dp.tag_id,
                            dp.timestamp_ms,
                            new_val,
                        ));
                    }
                }
            }
        }

        (measurements_by_date, alarm_event_by_date, sp_logs_by_date)
    }

    /// Startet den Batch-Writer inkl. Alarm-/Ereignis- und Sollwertänderungs-Protokollierung.
    pub async fn start_batch_writer(
        self: Arc<Self>,
        mut rx: mpsc::Receiver<DataPoint>,
        cancel_token: CancellationToken,
        notifications: Option<&Arc<NotificationStore>>,
    ) {
        let mut buffer: Vec<DataPoint> = Vec::with_capacity(BUFFER_CAPACITY);
        let mut pending_write_batch = None;
        let mut consecutive_flush_errors = 0_u32;
        let mut interval =
            tokio::time::interval(tokio::time::Duration::from_millis(FLUSH_INTERVAL_MS));

        loop {
            tokio::select! {
                _ = cancel_token.cancelled() => {
                    while let Ok(dp) = rx.try_recv() {
                        buffer.push(dp);
                    }
                    self.flush_on_shutdown(
                        &mut buffer,
                        &mut pending_write_batch,
                        notifications,
                        &mut consecutive_flush_errors,
                    ).await;
                    break;
                }
                msg = rx.recv(), if buffer.len() < FLUSH_THRESHOLD && pending_write_batch.is_none() => {
                    match msg {
                        Some(dp) => {
                            buffer.push(dp);
                            if buffer.len() >= FLUSH_THRESHOLD {
                                self.flush_and_report(
                                    &mut buffer,
                                    &mut pending_write_batch,
                                    notifications,
                                    &mut consecutive_flush_errors,
                                ).await;
                            }
                        }
                        None => {
                            self.flush_on_shutdown(
                                &mut buffer,
                                &mut pending_write_batch,
                                notifications,
                                &mut consecutive_flush_errors,
                            ).await;
                            break;
                        }
                    }
                }
                _ = async {}, if rx.is_closed() => {
                    while let Ok(dp) = rx.try_recv() {
                        buffer.push(dp);
                    }
                    self.flush_on_shutdown(
                        &mut buffer,
                        &mut pending_write_batch,
                        notifications,
                        &mut consecutive_flush_errors,
                    ).await;
                    break;
                }
                _ = interval.tick() => {
                    if !buffer.is_empty() || pending_write_batch.is_some() {
                        self.flush_and_report(
                            &mut buffer,
                            &mut pending_write_batch,
                            notifications,
                            &mut consecutive_flush_errors,
                        ).await;
                    }
                }
            }
        }
    }

    async fn flush_on_shutdown(
        &self,
        buffer: &mut Vec<DataPoint>,
        pending_write_batch: &mut Option<PendingWriteBatch>,
        notifications: Option<&Arc<NotificationStore>>,
        consecutive_errors: &mut u32,
    ) {
        let deadline = Instant::now() + Duration::from_secs(SHUTDOWN_FLUSH_TIMEOUT_SECS);
        while !buffer.is_empty() || pending_write_batch.is_some() {
            self.flush_and_report(
                buffer,
                pending_write_batch,
                notifications,
                consecutive_errors,
            )
            .await;

            if buffer.is_empty() && pending_write_batch.is_none() {
                break;
            }
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let retry_delay = pending_write_batch
                .as_ref()
                .map(|batch| batch.next_retry_at.saturating_duration_since(now))
                .unwrap_or(Duration::from_millis(FLUSH_INTERVAL_MS));
            tokio::time::sleep(retry_delay.min(deadline.saturating_duration_since(now))).await;
        }
        Self::report_unflushed(buffer, pending_write_batch);
    }

    async fn flush_and_report(
        &self,
        buffer: &mut Vec<DataPoint>,
        pending_write_batch: &mut Option<PendingWriteBatch>,
        notifications: Option<&Arc<NotificationStore>>,
        consecutive_errors: &mut u32,
    ) {
        match self
            .flush_buffer(buffer, pending_write_batch, notifications)
            .await
        {
            Ok(()) => *consecutive_errors = 0,
            Err(err) => {
                *consecutive_errors = consecutive_errors.saturating_add(1);
                if *consecutive_errors == 1 || (*consecutive_errors).is_multiple_of(10) {
                    tracing::error!(
                        "Batch-Daten konnten nicht vorbereitet werden; {} Messpunkte bleiben im Puffer: {err:#}",
                        buffer.len()
                    );
                }
            }
        }
    }

    fn report_unflushed(buffer: &[DataPoint], pending_write_batch: &Option<PendingWriteBatch>) {
        let pending_rows = pending_write_batch
            .as_ref()
            .map(PendingWriteBatch::row_count)
            .unwrap_or(0);
        if !buffer.is_empty() || pending_rows > 0 {
            tracing::error!(
                "Batch-Writer beendet mit {} ungepufferten Messpunkten und {} noch nicht gespeicherten Datenbankzeilen",
                buffer.len(),
                pending_rows
            );
        }
    }

    pub(super) async fn write_rows_to_pool(
        &self,
        pool: &SqlitePool,
        rows: &[(i64, i64, f64)],
        ignore_conflicts: bool,
    ) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }

        let sql = if ignore_conflicts {
            "INSERT OR IGNORE INTO measurements (tag_id, ts, val) VALUES (?, ?, ?)"
        } else {
            "INSERT OR REPLACE INTO measurements (tag_id, ts, val) VALUES (?, ?, ?)"
        };

        let mut tx = pool.begin().await?;
        for (tag_id, ts, val) in rows {
            sqlx::query(sql)
                .bind(tag_id)
                .bind(ts)
                .bind(val)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub(super) async fn write_alarm_event_logs_to_pool(
        &self,
        pool: &SqlitePool,
        entries: &[AlarmEventLogEntry],
    ) -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        self.ensure_daily_log_schema(pool).await?;

        let mut tx = pool.begin().await?;
        for e in entries {
            sqlx::query(
                "INSERT INTO alarm_event_logs (timestamp_ms, tag_id, tag_name, category, event_type, username, message)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(e.timestamp_ms)
            .bind(e.tag_id)
            .bind(&e.tag_name)
            .bind(&e.category)
            .bind(&e.event_type)
            .bind(&e.username)
            .bind(&e.message)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        self.invalidate_active_alarm_cache();
        Ok(())
    }

    pub(super) async fn write_setpoint_change_logs_to_pool(
        &self,
        pool: &SqlitePool,
        entries: &[SetpointChangeLogEntry],
    ) -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        self.ensure_daily_log_schema(pool).await?;

        let mut tx = pool.begin().await?;
        for e in entries {
            sqlx::query(
                "INSERT INTO setpoint_change_logs (timestamp_ms, tag_id, tag_name, old_value, new_value, unit, username, source)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(e.timestamp_ms)
            .bind(e.tag_id)
            .bind(&e.tag_name)
            .bind(e.old_value)
            .bind(e.new_value)
            .bind(&e.unit)
            .bind(&e.username)
            .bind(&e.source)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn flush_buffer(
        &self,
        buffer: &mut Vec<DataPoint>,
        pending_write_batch: &mut Option<PendingWriteBatch>,
        notifications: Option<&Arc<NotificationStore>>,
    ) -> Result<()> {
        if pending_write_batch.is_some() {
            self.retry_pending_write_batch(pending_write_batch).await;
            if pending_write_batch.is_some() {
                return Ok(());
            }
        }
        if buffer.is_empty() {
            return Ok(());
        }

        buffer.sort_by_key(|dp| dp.timestamp_ms);
        let rules = self.get_tag_write_rules().await?;
        let tags_map = self.load_tags_map().await?;
        let sp_tag_ids = self.load_setpoint_tag_ids().await?;

        let (meas_by_date, alarm_event_by_date, sp_by_date) = self
            .process_buffer(buffer, &rules, &tags_map, &sp_tag_ids, notifications)
            .await;

        let batch = PendingWriteBatch {
            measurements_by_date: meas_by_date,
            alarm_event_by_date,
            setpoint_change_by_date: sp_by_date,
            retry_attempts: 0,
            next_retry_at: Instant::now(),
        };
        if !batch.is_empty() {
            *pending_write_batch = Some(batch);
        }

        self.retry_pending_write_batch(pending_write_batch).await;
        Ok(())
    }

    async fn retry_pending_write_batch(&self, pending_write_batch: &mut Option<PendingWriteBatch>) {
        let Some(mut batch) = pending_write_batch.take() else {
            return;
        };
        if batch.next_retry_at > Instant::now() {
            *pending_write_batch = Some(batch);
            return;
        }

        let mut errors = Vec::new();
        let measurement_dates: Vec<_> = batch.measurements_by_date.keys().copied().collect();
        for date in measurement_dates {
            let result = match self.get_daily_pool(date).await {
                Ok(pool) => match batch.measurements_by_date.get(&date) {
                    Some(rows) => self.write_rows_to_pool(&pool, rows, false).await,
                    None => continue,
                },
                Err(err) => Err(err),
            };
            match result {
                Ok(()) => {
                    batch.measurements_by_date.remove(&date);
                }
                Err(err) => errors.push(format!("Messwerte für {date}: {err:#}")),
            }
        }

        let alarm_dates: Vec<_> = batch.alarm_event_by_date.keys().copied().collect();
        for date in alarm_dates {
            let result = match self.get_daily_pool(date).await {
                Ok(pool) => match batch.alarm_event_by_date.get(&date) {
                    Some(entries) => self.write_alarm_event_logs_to_pool(&pool, entries).await,
                    None => continue,
                },
                Err(err) => Err(err),
            };
            match result {
                Ok(()) => {
                    batch.alarm_event_by_date.remove(&date);
                }
                Err(err) => errors.push(format!("Alarm-/Ereignisprotokoll für {date}: {err:#}")),
            }
        }

        let setpoint_dates: Vec<_> = batch.setpoint_change_by_date.keys().copied().collect();
        for date in setpoint_dates {
            let result = match self.get_daily_pool(date).await {
                Ok(pool) => match batch.setpoint_change_by_date.get(&date) {
                    Some(entries) => {
                        self.write_setpoint_change_logs_to_pool(&pool, entries)
                            .await
                    }
                    None => continue,
                },
                Err(err) => Err(err),
            };
            match result {
                Ok(()) => {
                    batch.setpoint_change_by_date.remove(&date);
                }
                Err(err) => errors.push(format!("Sollwertprotokoll für {date}: {err:#}")),
            }
        }

        if batch.is_empty() {
            return;
        }

        batch.retry_attempts = batch.retry_attempts.saturating_add(1);
        let multiplier = 1_u64 << batch.retry_attempts.min(6);
        let retry_delay_ms = (WRITE_RETRY_BASE_MS * multiplier).min(WRITE_RETRY_MAX_MS);
        batch.next_retry_at = Instant::now() + Duration::from_millis(retry_delay_ms);
        if batch.retry_attempts == 1 || batch.retry_attempts.is_multiple_of(10) {
            tracing::error!(
                "Batch-Schreiben fehlgeschlagen (Versuch {}); {} Zeilen bleiben ausstehend, erneuter Versuch in {} ms: {}",
                batch.retry_attempts,
                batch.row_count(),
                retry_delay_ms,
                errors.join("; ")
            );
        }
        *pending_write_batch = Some(batch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;
    use std::{
        path::PathBuf,
        sync::atomic::AtomicU64,
        time::{SystemTime, UNIX_EPOCH},
    };
    use tokio::sync::{Mutex, RwLock};

    async fn test_database() -> (DatabaseManager, PathBuf) {
        let unique_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let data_dir = std::env::temp_dir().join(format!(
            "s7_opcua_logger_batch_writer_{}_{}",
            std::process::id(),
            unique_id
        ));
        std::fs::create_dir_all(&data_dir).unwrap();

        let config_pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        let db = DatabaseManager {
            config_pool,
            data_dir: data_dir.clone(),
            daily_pools: RwLock::new(HashMap::new()),
            tag_states: RwLock::new(HashMap::new()),
            live_values: RwLock::new(HashMap::new()),
            dashboard_leases: RwLock::new(HashMap::new()),
            alarm_armed_states: RwLock::new(HashMap::new()),
            pending_ui_writes: RwLock::new(HashMap::new()),
            active_alarm_cache: RwLock::new(None),
            active_alarm_cache_refresh: Mutex::new(()),
            active_alarm_generation: AtomicU64::new(0),
        };
        db.init_config_schema().await.unwrap();

        (db, data_dir)
    }

    #[tokio::test]
    async fn config_read_failure_leaves_buffer_unprocessed() {
        let (db, data_dir) = test_database().await;
        sqlx::query("DROP TABLE setpoint_items")
            .execute(&db.config_pool)
            .await
            .unwrap();

        let mut buffer = vec![DataPoint {
            tag_id: 1,
            timestamp_ms: Utc::now().timestamp_millis(),
            value: crate::models::TypedValue::Real(12.5),
        }];
        let mut pending_write_batch = None;
        let result = db
            .flush_buffer(&mut buffer, &mut pending_write_batch, None)
            .await;

        assert!(result.is_err());
        assert_eq!(buffer.len(), 1);
        assert!(db.tag_states.read().await.is_empty());
        assert!(pending_write_batch.is_none());

        db.shutdown_and_checkpoint().await;
        std::fs::remove_dir_all(data_dir).unwrap();
    }

    #[tokio::test]
    async fn failed_measurement_batch_is_retained_and_retried() {
        let (db, data_dir) = test_database().await;
        let date = Utc::now().date_naive();
        let (pool, _) = db.open_daily_pool_internal(date).await.unwrap();
        sqlx::query(
            "CREATE TRIGGER reject_measurement_insert
             BEFORE INSERT ON measurements
             BEGIN
                 SELECT RAISE(FAIL, 'injected write failure');
             END;",
        )
        .execute(&pool)
        .await
        .unwrap();

        let mut pending_write_batch = Some(PendingWriteBatch {
            measurements_by_date: HashMap::from([(
                date,
                vec![(1, Utc::now().timestamp_millis(), 12.5)],
            )]),
            alarm_event_by_date: HashMap::new(),
            setpoint_change_by_date: HashMap::new(),
            retry_attempts: 0,
            next_retry_at: Instant::now(),
        });
        db.retry_pending_write_batch(&mut pending_write_batch).await;

        let retained = pending_write_batch.as_mut().unwrap();
        assert_eq!(retained.row_count(), 1);
        assert_eq!(retained.retry_attempts, 1);

        sqlx::query("DROP TRIGGER reject_measurement_insert")
            .execute(&pool)
            .await
            .unwrap();
        pending_write_batch.as_mut().unwrap().next_retry_at = Instant::now();
        db.retry_pending_write_batch(&mut pending_write_batch).await;

        assert!(pending_write_batch.is_none());
        let written_rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM measurements")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(written_rows, 1);

        db.shutdown_and_checkpoint().await;
        std::fs::remove_dir_all(data_dir).unwrap();
    }
}
