use super::{DatabaseManager, TagFilterState, DEFAULT_DEADBAND};
use crate::models::DataPoint;
use anyhow::Result;
use chrono::{DateTime, NaiveDate};
use sqlx::SqlitePool;
use std::{collections::HashMap, sync::Arc};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// Kapazität des internen Schreibpuffers im Batch-Writer.
const BUFFER_CAPACITY: usize = 2000;
/// Batch-Größe, ab der ein Flush sofort ausgelöst wird.
const FLUSH_THRESHOLD: usize = 1000;
/// Periodisches Flush-Intervall in Millisekunden.
const FLUSH_INTERVAL_MS: u64 = 500;

impl DatabaseManager {
    /// Normalisiert einen Deadband-Wert auf eine gültige, nicht-negative endliche Zahl.
    fn sanitize_deadband(value: f64) -> f64 {
        if value.is_finite() && value >= 0.0 {
            value
        } else {
            DEFAULT_DEADBAND
        }
    }

    /// Lädt für alle Tags den bereinigten Deadband-Schwellwert sowie das `log_enabled`-Flag.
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

    /// Aktualisiert `live_values` für alle eingehenden Punkte und filtert log-fähige Punkte nach Deadband.
    async fn filter_buffer_by_deadband(
        &self,
        buffer: &mut Vec<DataPoint>,
        rules: &HashMap<i64, (f64, bool)>,
    ) -> HashMap<NaiveDate, Vec<(i64, i64, f64)>> {
        let mut by_date: HashMap<NaiveDate, Vec<(i64, i64, f64)>> = HashMap::new();
        let mut states = self.tag_states.write().await;
        let mut live = self.live_values.write().await;

        for dp in buffer.drain(..) {
            let new_val = dp.value.as_f64();

            // Live-Wert immer für Dashboards bereitstellen (auch bei `log_enabled = false`)
            live.insert(
                dp.tag_id,
                crate::models::LiveTagValue {
                    tag_id: dp.tag_id,
                    timestamp_ms: dp.timestamp_ms,
                    value: new_val,
                },
            );

            let (threshold, log_enabled) = rules
                .get(&dp.tag_id)
                .copied()
                .unwrap_or((DEFAULT_DEADBAND, true));

            if !log_enabled {
                continue;
            }

            let Some(dt) = DateTime::from_timestamp_millis(dp.timestamp_ms) else {
                continue;
            };
            let date = dt.date_naive();

            match states.get_mut(&dp.tag_id) {
                None => {
                    states.insert(
                        dp.tag_id,
                        TagFilterState {
                            last_written_val: new_val,
                            last_seen_val: new_val,
                        },
                    );
                    by_date
                        .entry(date)
                        .or_default()
                        .push((dp.tag_id, dp.timestamp_ms, new_val));
                }
                Some(state) => {
                    state.last_seen_val = new_val;
                    if (new_val - state.last_written_val).abs() >= threshold {
                        state.last_written_val = new_val;
                        by_date.entry(date).or_default().push((
                            dp.tag_id,
                            dp.timestamp_ms,
                            new_val,
                        ));
                    }
                }
            }
        }

        by_date
    }

    /// Startet den Hintergrund-Task zum Puffern und transaktionalen Schreiben von Messwerten.
    pub async fn start_batch_writer(
        self: Arc<Self>,
        mut rx: mpsc::Receiver<DataPoint>,
        cancel_token: CancellationToken,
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
                        self.flush_buffer(&mut buffer).await;
                    }
                    break;
                }
                msg = rx.recv() => {
                    match msg {
                        Some(dp) => {
                            buffer.push(dp);
                            if buffer.len() >= FLUSH_THRESHOLD {
                                self.flush_buffer(&mut buffer).await;
                            }
                        }
                        None => {
                            if !buffer.is_empty() {
                                self.flush_buffer(&mut buffer).await;
                            }
                            break;
                        }
                    }
                }
                _ = interval.tick() => {
                    if !buffer.is_empty() {
                        self.flush_buffer(&mut buffer).await;
                    }
                }
            }
        }
    }

    /// Extrahiert alle eindeutigen Tagesdaten aus dem Puffer in chronologischer Reihenfolge.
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

    /// Stellt für alle im Puffer vorkommenden Tage den jeweiligen Datenbank-Pool bereit.
    async fn ensure_pools_for_buffer(&self, buffer: &[DataPoint]) {
        for date in Self::extract_distinct_dates(buffer) {
            let _ = self.get_daily_pool(date).await;
        }
    }

    /// Schreibt eine Liste von `(tag_id, ts, val)`-Zeilen innerhalb einer SQLite-Transaktion.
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

    /// Sortiert, filtert und persistiert gepufferte Datenpunkte tagweise.
    async fn flush_buffer(&self, buffer: &mut Vec<DataPoint>) {
        if buffer.is_empty() {
            return;
        }

        buffer.sort_by_key(|dp| dp.timestamp_ms);
        self.ensure_pools_for_buffer(buffer).await;

        // let deadbands = self.get_tag_deadbands().await;
        // let by_date = self.filter_buffer_by_deadband(buffer, &deadbands).await;
        let rules = self.get_tag_write_rules().await;
        let by_date = self.filter_buffer_by_deadband(buffer, &rules).await;

        for (date, rows) in by_date {
            if let Ok(pool) = self.get_daily_pool(date).await {
                let _ = self.write_rows_to_pool(&pool, &rows, false).await;
            }
        }
    }
}
