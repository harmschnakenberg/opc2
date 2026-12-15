use super::{DatabaseManager, TagFilterState, DEFAULT_DEADBAND};
use crate::models::{
    AlarmEventLogEntry, DataPoint, LogCategory, SetpointChangeLogEntry, TagConfig,
};
use crate::notifications::{MessageSeverity, NotificationKind, NotificationStore};
use anyhow::Result;
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

const BUFFER_CAPACITY: usize = 2000;
const FLUSH_THRESHOLD: usize = 1000;
const FLUSH_INTERVAL_MS: u64 = 500;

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

    async fn get_tag_write_rules(&self) -> HashMap<i64, (f64, bool)> {
        let rows =
            sqlx::query_as::<_, (i64, f64, bool)>("SELECT id, deadband, log_enabled FROM tags")
                .fetch_all(&self.config_pool)
                .await;

        match rows {
            Ok(list) => list
                .into_iter()
                .map(|(id, db_val, log_enabled)| {
                    (id, (Self::sanitize_deadband(db_val), log_enabled))
                })
                .collect(),
            Err(_) => HashMap::new(),
        }
    }

    async fn load_tags_map(&self) -> HashMap<i64, TagConfig> {
        sqlx::query_as::<_, TagConfig>("SELECT * FROM tags")
            .fetch_all(&self.config_pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|t| (t.id, t))
            .collect()
    }

    async fn load_setpoint_tag_ids(&self) -> HashSet<i64> {
        sqlx::query_scalar::<_, i64>("SELECT DISTINCT setpoint_tag_id FROM setpoint_items")
            .fetch_all(&self.config_pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .collect()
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
                                        message: format!("Alarm '{}' gekommen (TRUE)", tag.name),
                                    },
                                );

                                if let Some(store) = notifications {
                                    let severity = if tag.log_category == LogCategory::AlarmP1 {
                                        MessageSeverity::Error
                                    } else {
                                        MessageSeverity::Warning
                                    };
                                    let title = if tag.log_category == LogCategory::AlarmP1 {
                                        format!("Alarm Prio 1: {}", tag.name)
                                    } else {
                                        format!("Alarm Prio 2: {}", tag.name)
                                    };
                                    let _ = store
                                        .push(
                                            Some(tag.plc_id),
                                            None,
                                            NotificationKind::AlarmTriggered,
                                            severity,
                                            title,
                                            format!(
                                                "Tag '{}' ({}) ist auf TRUE gewechselt.",
                                                tag.name, tag.node_id
                                            ),
                                            "Unter Alarme prüfen und bei Bedarf quittieren.",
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
                                            message: format!(
                                                "Alarm '{}' gegangen (FALSE)",
                                                tag.name
                                            ),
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
                                    message: format!("Ereignis '{}' ausgelöst", tag.name),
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
        let mut interval =
            tokio::time::interval(tokio::time::Duration::from_millis(FLUSH_INTERVAL_MS));

        loop {
            tokio::select! {
                _ = cancel_token.cancelled() => {
                    while let Ok(dp) = rx.try_recv() {
                        buffer.push(dp);
                    }
                    if !buffer.is_empty() {
                        self.flush_buffer(&mut buffer, notifications).await;
                    }
                    break;
                }
                msg = rx.recv() => {
                    match msg {
                        Some(dp) => {
                            buffer.push(dp);
                            if buffer.len() >= FLUSH_THRESHOLD {
                                self.flush_buffer(&mut buffer, notifications).await;
                            }
                        }
                        None => {
                            if !buffer.is_empty() {
                                self.flush_buffer(&mut buffer, notifications).await;
                            }
                            break;
                        }
                    }
                }
                _ = interval.tick() => {
                    if !buffer.is_empty() {
                        self.flush_buffer(&mut buffer, notifications).await;
                    }
                }
            }
        }
    }

    fn extract_distinct_dates(buffer: &[DataPoint]) -> Vec<NaiveDate> {
        let mut dates = Vec::new();
        for dp in buffer {
            if let Some(dt) = DateTime::from_timestamp_millis(dp.timestamp_ms) {
                let date = dt.date_naive();
                if !dates.contains(&date) {
                    dates.push(date);
                }
            }
        }
        dates
    }

    async fn ensure_pools_for_buffer(&self, buffer: &[DataPoint]) {
        for date in Self::extract_distinct_dates(buffer) {
            if let Ok(pool) = self.get_daily_pool(date).await {
                let _ = self.ensure_daily_log_schema(&pool).await;
            }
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
        notifications: Option<&Arc<NotificationStore>>,
    ) {
        if buffer.is_empty() {
            return;
        }

        buffer.sort_by_key(|dp| dp.timestamp_ms);
        self.ensure_pools_for_buffer(buffer).await;

        let rules = self.get_tag_write_rules().await;
        let tags_map = self.load_tags_map().await;
        let sp_tag_ids = self.load_setpoint_tag_ids().await;

        let (meas_by_date, alarm_event_by_date, sp_by_date) = self
            .process_buffer(buffer, &rules, &tags_map, &sp_tag_ids, notifications)
            .await;

        for (date, rows) in meas_by_date {
            if let Ok(pool) = self.get_daily_pool(date).await {
                let _ = self.write_rows_to_pool(&pool, &rows, false).await;
            }
        }
        for (date, entries) in alarm_event_by_date {
            if let Ok(pool) = self.get_daily_pool(date).await {
                let _ = self.write_alarm_event_logs_to_pool(&pool, &entries).await;
            }
        }
        for (date, entries) in sp_by_date {
            if let Ok(pool) = self.get_daily_pool(date).await {
                let _ = self
                    .write_setpoint_change_logs_to_pool(&pool, &entries)
                    .await;
            }
        }
    }
}
