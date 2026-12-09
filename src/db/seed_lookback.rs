use super::{DatabaseManager, TagFilterState};
use anyhow::Result;
use chrono::{NaiveDate, TimeZone, Utc};
use sqlx::SqlitePool;
use std::collections::HashMap;

/// Maximale Anzahl an Tagen, die beim Nachladen historischer Werte rückwärts geprüft werden.
const LOOKBACK_DAYS: usize = 7;

impl DatabaseManager {
    /// Liefert den Pool für `date` und schreibt bei einer neu erstellten Tagesdatei Seed-Werte.
    pub(crate) async fn get_daily_pool(&self, date: NaiveDate) -> Result<SqlitePool> {
        let (pool, created_now) = self.open_daily_pool_internal(date).await?;
        if created_now {
            self.write_day_seed_values(&pool, date).await;
            self.vacuum_previous_day_db(date).await;
        }
        Ok(pool)
    }

    /// Schließt den Pool des Vortags (falls geöffnet), führt ein WAL-Checkpoint aus
    /// und verdichtet die vorherige Tagesdatei im Hintergrund mit `VACUUM`.
    async fn vacuum_previous_day_db(&self, current_date: NaiveDate) {
        let Some(prev_date) = current_date.pred_opt() else {
            return;
        };
        let prev_key = prev_date.format("%Y-%m-%d").to_string();
        let prev_path = self.daily_db_path(prev_date);

        if !prev_path.exists() {
            return;
        }

        // Falls der Pool des Vortags noch im Cache liegt, sauber checkpointen und schließen
        let prev_pool = {
            let mut guard = self.daily_pools.write().await;
            guard.remove(&prev_key)
        };
        if let Some(pool) = prev_pool {
            Self::checkpoint_and_close_pool(&format!("Tages-DB ({prev_key})"), pool).await;
        }

        let Some(path_str) = prev_path.to_str().map(ToString::to_string) else {
            return;
        };

        tokio::spawn(async move {
            match Self::connect_sqlite(&path_str).await {
                Ok(vac_pool) => {
                    if let Err(err) = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE);")
                        .execute(&vac_pool)
                        .await
                    {
                        tracing::warn!(
                            "WAL-Checkpoint vor VACUUM für {path_str} fehlgeschlagen: {err:?}"
                        );
                    }
                    if let Err(err) = sqlx::query("VACUUM;").execute(&vac_pool).await {
                        tracing::warn!("VACUUM für {path_str} fehlgeschlagen: {err:?}");
                    } else {
                        tracing::info!("VACUUM für {path_str} abgeschlossen.");
                    }
                    vac_pool.close().await;
                }
                Err(err) => {
                    tracing::warn!("Konnte {path_str} für VACUUM nicht öffnen: {err:?}");
                }
            }
        });
    }
    
    /// Öffnet oder erstellt den Tages-Pool ohne Seed-Schreiben (verhindert Rekursion).
    pub(crate) async fn open_daily_pool_internal(
        &self,
        date: NaiveDate,
    ) -> Result<(SqlitePool, bool)> {
        let date_str = date.format("%Y-%m-%d").to_string();

        if let Some(pool) = self.daily_pools.read().await.get(&date_str).cloned() {
            return Ok((pool, false));
        }

        let db_path = self.daily_db_path(date);
        let is_new_file = !db_path.exists();

        let mut write_guard = self.daily_pools.write().await;
        if let Some(pool) = write_guard.get(&date_str) {
            return Ok((pool.clone(), false));
        }

        let path_str = db_path
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Ungültiger Datenbankpfad für {}", date_str))?;
        let pool = Self::connect_sqlite(path_str).await?;

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS measurements (
                tag_id INTEGER NOT NULL,
                ts INTEGER NOT NULL,
                val REAL NOT NULL,
                PRIMARY KEY (tag_id, ts)
            ) WITHOUT ROWID;",
        )
        .execute(&pool)
        .await?;

        if is_new_file {
            if let Err(err) = self.write_config_snapshot(&pool, date).await {
                tracing::warn!(
                    "Konfigurations-Snapshot für {} konnte nicht gespeichert werden: {err:?}",
                    date_str
                );
            }
        }

        write_guard.insert(date_str, pool.clone());
        Ok((pool, is_new_file))
    }

    /// Ermittelt die Kandidaten-Seed-Werte für `date` aus Vortagen und aktuellem `tag_states`.
    async fn collect_seed_values(&self, date: NaiveDate) -> HashMap<i64, f64> {
        let mut seeds = self.load_previous_day_latest_values(date).await;
        let states_guard = self.tag_states.read().await;
        for (&tag_id, state) in states_guard.iter() {
            seeds.insert(tag_id, state.last_seen_val);
        }
        seeds
    }

    /// Schreibt Seed-Werte für `00:00:00.000` UTC in eine neu angelegte Tagesdatenbank.
    async fn write_day_seed_values(&self, pool: &SqlitePool, date: NaiveDate) {
        let Some(naive_midnight) = date.and_hms_opt(0, 0, 0) else {
            return;
        };
        let day_start_ms = Utc.from_utc_datetime(&naive_midnight).timestamp_millis();
        let seeds = self.collect_seed_values(date).await;

        if seeds.is_empty() {
            return;
        }

        let rows: Vec<(i64, i64, f64)> = seeds
            .into_iter()
            .map(|(tag_id, seed_val)| (tag_id, day_start_ms, seed_val))
            .collect();

        let _ = self.write_rows_to_pool(pool, &rows, true).await;
    }

    /// Liest aus einem einzelnen Tages-Pool den jeweils letzten gespeicherten Wert pro `tag_id`.
    async fn fetch_latest_values_for_pool(&self, pool: &SqlitePool) -> Vec<(i64, f64)> {
        sqlx::query_as::<_, (i64, f64)>(
            "SELECT m.tag_id, m.val
             FROM measurements m
             INNER JOIN (
                 SELECT tag_id, MAX(ts) AS max_ts
                 FROM measurements
                 GROUP BY tag_id
             ) latest
             ON m.tag_id = latest.tag_id AND m.ts = latest.max_ts",
        )
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    }

    /// Sammelt ab `start_date` bis zu `days_back` Tage rückwärts den jeweils jüngsten Wert pro Tag.
    async fn collect_latest_values_backward(
        &self,
        start_date: NaiveDate,
        days_back: usize,
    ) -> HashMap<i64, f64> {
        let mut latest_map = HashMap::new();
        let mut candidate_opt = Some(start_date);

        for _ in 0..days_back {
            let Some(date) = candidate_opt else {
                break;
            };

            let db_path = self.daily_db_path(date);
            if db_path.exists() {
                if let Ok((pool, _)) = self.open_daily_pool_internal(date).await {
                    for (tag_id, val) in self.fetch_latest_values_for_pool(&pool).await {
                        latest_map.entry(tag_id).or_insert(val);
                    }
                }
            }

            candidate_opt = date.pred_opt();
        }

        latest_map
    }

    /// Lädt letzte Werte aus bis zu 7 Tagen vor `date`.
    async fn load_previous_day_latest_values(&self, date: NaiveDate) -> HashMap<i64, f64> {
        let Some(prev_date) = date.pred_opt() else {
            return HashMap::new();
        };
        self.collect_latest_values_backward(prev_date, LOOKBACK_DAYS)
            .await
    }

    /// Initialisiert `tag_states` beim Start aus den letzten 7 Tagen.
    pub(crate) async fn init_tag_states_from_history(&self) {
        let collected = self
            .collect_latest_values_backward(Utc::now().date_naive(), LOOKBACK_DAYS)
            .await;
        if collected.is_empty() {
            return;
        }

        let mut states = self.tag_states.write().await;
        for (tag_id, val) in collected {
            states.entry(tag_id).or_insert(TagFilterState {
                last_written_val: val,
                last_seen_val: val,
            });
        }
    }
}
