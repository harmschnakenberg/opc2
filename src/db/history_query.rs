use super::DatabaseManager;
use crate::models::{
    AlarmEventLogEntry, ApiDataPoint, SetpointChangeLogEntry, TypedValue, ValueKind,
};
use anyhow::Result;
use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use serde::Serialize;
use sqlx::{QueryBuilder, Sqlite};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize)]
pub struct ActiveAlarmDto {
    pub tag_id: i64,
    pub tag_name: String,
    pub category: String,
    pub came_timestamp_ms: i64,
    pub last_timestamp_ms: i64,
    pub acknowledged: bool,
    pub ack_timestamp_ms: Option<i64>,
    pub ack_username: Option<String>,
    pub message: String,
    pub node_id: Option<String>,
}

impl DatabaseManager {
    /// Ermittelt alle vorhandenen `data_YYYY-MM-DD.sqlite`-Datenbanken sortiert nach Datum.
    pub fn list_available_daily_dates(&self) -> Result<Vec<NaiveDate>> {
        let mut dates = Vec::new();
        if !self.data_dir.exists() {
            return Ok(dates);
        }
        for entry in std::fs::read_dir(&self.data_dir)? {
            let entry = entry?;
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if let Some(rest) = s.strip_prefix("data_") {
                if let Some(date_str) = rest.strip_suffix(".sqlite") {
                    if let Ok(d) = NaiveDate::parse_from_str(date_str, "%Y-%m-%d") {
                        dates.push(d);
                    }
                }
            }
        }
        dates.sort();
        Ok(dates)
    }

    pub async fn get_snapshot_tag_meta(
        &self,
        date: NaiveDate,
        tag_id: i64,
    ) -> Result<Option<(String, ValueKind)>> {
        let db_path = self.daily_db_path(date);
        if !db_path.exists() {
            return Ok(None);
        }

        let (pool, _) = self.open_daily_pool_internal(date).await?;
        let row = sqlx::query_as::<_, (String, ValueKind)>(
            "SELECT name, data_type FROM config_snapshot_tags WHERE id = ?",
        )
        .bind(tag_id)
        .fetch_optional(&pool)
        .await;

        match row {
            Ok(meta) => Ok(meta),
            Err(sqlx::Error::Database(db_err)) if db_err.message().contains("no such table") => {
                Ok(None)
            }
            Err(err) => Err(err.into()),
        }
    }

    pub async fn resolve_tag_meta_with_snapshot(
        &self,
        tag_id: i64,
        candidate_dates: &[NaiveDate],
    ) -> Result<Option<(String, ValueKind)>> {
        if let Some(live_meta) = self.get_tag_meta(tag_id).await? {
            return Ok(Some(live_meta));
        }

        for &date in candidate_dates.iter().rev() {
            if let Some(snap_meta) = self.get_snapshot_tag_meta(date, tag_id).await? {
                return Ok(Some(snap_meta));
            }
        }

        Ok(None)
    }

    async fn resolve_value_kind_for_range(
        &self,
        tag_id: i64,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<ValueKind> {
        let data_type: Option<ValueKind> =
            sqlx::query_scalar("SELECT data_type FROM tags WHERE id = ?")
                .bind(tag_id)
                .fetch_optional(&self.config_pool)
                .await?;

        if let Some(kind) = data_type {
            return Ok(kind);
        }

        let mut current = end_date;
        while current >= start_date {
            if let Some((_, kind)) = self.get_snapshot_tag_meta(current, tag_id).await? {
                return Ok(kind);
            }
            let Some(prev) = current.pred_opt() else {
                break;
            };
            current = prev;
        }

        Ok(ValueKind::Real)
    }

    async fn query_single_day(
        &self,
        date: NaiveDate,
        tag_id: i64,
        start_ms: i64,
        end_ms: i64,
        kind: ValueKind,
    ) -> Result<Vec<ApiDataPoint>> {
        let db_path = self.daily_db_path(date);
        if !db_path.exists() {
            return Ok(Vec::new());
        }

        let (pool, _) = self.open_daily_pool_internal(date).await?;
        let rows = sqlx::query_as::<_, (i64, f64)>(
            "SELECT ts, val FROM measurements WHERE tag_id = ? AND ts >= ? AND ts <= ? ORDER BY ts ASC",
        )
        .bind(tag_id)
        .bind(start_ms)
        .bind(end_ms)
        .fetch_all(&pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|(ts, raw_val)| ApiDataPoint {
                ts,
                val: TypedValue::from_storage(kind, raw_val),
            })
            .collect())
    }

    pub async fn query_history(
        &self,
        tag_id: i64,
        start_ms: i64,
        end_ms: i64,
    ) -> Result<Vec<ApiDataPoint>> {
        let start_dt = Utc.timestamp_millis_opt(start_ms).unwrap().date_naive();
        let end_dt = Utc.timestamp_millis_opt(end_ms).unwrap().date_naive();
        let kind = self
            .resolve_value_kind_for_range(tag_id, start_dt, end_dt)
            .await?;

        let mut results = Vec::new();
        let mut current_date = start_dt;

        while current_date <= end_dt {
            let mut day_points = self
                .query_single_day(current_date, tag_id, start_ms, end_ms, kind)
                .await?;
            results.append(&mut day_points);
            current_date = current_date.succ_opt().unwrap();
        }

        Ok(results)
    }

    /// Fragt Alarm- und Ereigniseinträge über mehrere Tagesdatenbanken hinweg ab. Maximal 2000 Ergebnisse.
    pub async fn query_alarm_event_logs(
        &self,
        categories: &[&str],
        event_types: Option<&[&str]>,
        name_filter: Option<&str>,
        start_ms: Option<i64>,
        end_ms: Option<i64>,
    ) -> Result<Vec<AlarmEventLogEntry>> {
        let mut dates = self.list_available_daily_dates()?;
        if let Some(s_ms) = start_ms {
            if let Some(dt) = DateTime::from_timestamp_millis(s_ms) {
                dates.retain(|d| *d >= dt.date_naive());
            }
        }
        if let Some(e_ms) = end_ms {
            if let Some(dt) = DateTime::from_timestamp_millis(e_ms) {
                dates.retain(|d| *d <= dt.date_naive());
            }
        }

        let needle = name_filter
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase());

        let mut all = Vec::new();
        for date in dates {
            let (pool, _) = self.open_daily_pool_internal(date).await?;
            let rows = sqlx::query_as::<_, AlarmEventLogEntry>(
                "SELECT id, timestamp_ms, tag_id, tag_name, category, event_type, username, message
                 FROM alarm_event_logs
                 ORDER BY timestamp_ms DESC, id DESC LIMIT 2000",
            )
            .fetch_all(&pool)
            .await;

            let Ok(day_rows) = rows else {
                continue;
            };

            for r in day_rows {
                if !categories.is_empty() && !categories.iter().any(|c| *c == r.category) {
                    continue;
                }
                if let Some(ev_list) = event_types {
                    if !ev_list.is_empty() && !ev_list.iter().any(|ev| *ev == r.event_type) {
                        continue;
                    }
                }
                if let Some(ts_min) = start_ms {
                    if r.timestamp_ms < ts_min {
                        continue;
                    }
                }
                if let Some(ts_max) = end_ms {
                    if r.timestamp_ms > ts_max {
                        continue;
                    }
                }
                if let Some(ref q) = needle {
                    if !r.tag_name.to_ascii_lowercase().contains(q)
                        && !r.message.to_ascii_lowercase().contains(q)
                    {
                        continue;
                    }
                }
                all.push(r);
            }
        }

        all.sort_by(|a, b| {
            b.timestamp_ms
                .cmp(&a.timestamp_ms)
                .then_with(|| b.id.cmp(&a.id))
        });
        Ok(all)
    }

    /// Ermittelt tagesübergreifend alle aktuell aktiven (`true`) Alarme pro Tag
    /// (auch wenn die Änderung mehrere Tage zurückliegt).
    pub async fn query_active_alarms(
        &self,
        category_filter: Option<&str>,
        name_filter: Option<&str>,
    ) -> Result<Vec<ActiveAlarmDto>> {
        self.query_active_alarms_with_status(category_filter, name_filter)
            .await
            .map(|(alarms, _)| alarms)
    }

    pub async fn query_active_alarms_with_status(
        &self,
        category_filter: Option<&str>,
        name_filter: Option<&str>,
    ) -> Result<(Vec<ActiveAlarmDto>, bool)> {
        let cached = self.cached_active_alarms().await?;
        let has_active_alarms = !cached.is_empty();
        let needle = name_filter
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase());

        let mut active_list: Vec<ActiveAlarmDto> = Vec::new();
        for alarm in cached.iter() {
            let matches_cat = category_filter
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != "all")
                .map(|cat| alarm.category == cat)
                .unwrap_or(true);
            if !matches_cat {
                continue;
            }

            let matches_name = needle
                .as_ref()
                .map(|q| {
                    alarm.tag_name.to_ascii_lowercase().contains(q)
                        || alarm.message.to_ascii_lowercase().contains(q)
                        || alarm
                            .ack_username
                            .as_deref()
                            .unwrap_or("")
                            .to_ascii_lowercase()
                            .contains(q)
                })
                .unwrap_or(true);
            if matches_name {
                active_list.push(alarm.clone());
            }
        }

        Ok((active_list, has_active_alarms))
    }

    async fn cached_active_alarms(&self) -> Result<Arc<Vec<ActiveAlarmDto>>> {
        loop {
            let generation = self.active_alarm_generation.load(Ordering::Acquire);
            if let Some((cached_generation, alarms)) = self.active_alarm_cache.read().await.clone()
            {
                if cached_generation == generation {
                    return Ok(alarms);
                }
            }

            let _refresh_guard = self.active_alarm_cache_refresh.lock().await;
            let generation = self.active_alarm_generation.load(Ordering::Acquire);
            if let Some((cached_generation, alarms)) = self.active_alarm_cache.read().await.clone()
            {
                if cached_generation == generation {
                    return Ok(alarms);
                }
            }

            let (loaded, cacheable) = self.load_active_alarms().await?;
            let alarms = Arc::new(loaded);
            if self.active_alarm_generation.load(Ordering::Acquire) != generation {
                continue;
            }

            if !cacheable {
                return Ok(alarms);
            }

            *self.active_alarm_cache.write().await = Some((generation, Arc::clone(&alarms)));
            if self.active_alarm_generation.load(Ordering::Acquire) == generation {
                return Ok(alarms);
            }
        }
    }

    async fn load_active_alarms(&self) -> Result<(Vec<ActiveAlarmDto>, bool)> {
        let dates = self.list_available_daily_dates()?;
        let mut chronological_entries = Vec::new();
        let mut cacheable = true;

        for date in dates {
            let (pool, _) = self.open_daily_pool_internal(date).await?;
            let rows = sqlx::query_as::<_, AlarmEventLogEntry>(
                "SELECT id, timestamp_ms, tag_id, tag_name, category, event_type, username, message
                 FROM alarm_event_logs
                 WHERE category IN ('alarm_p1', 'alarm_p2')
                 ORDER BY timestamp_ms ASC, id ASC",
            )
            .fetch_all(&pool)
            .await;
            match rows {
                Ok(rows) => chronological_entries.extend(rows),
                Err(sqlx::Error::Database(err)) if err.message().contains("no such table") => {}
                Err(err) => {
                    cacheable = false;
                    tracing::warn!(
                        "Alarmhistorie für {} konnte nicht vollständig geladen werden: {err:?}",
                        date
                    );
                }
            }
        }

        chronological_entries.sort_by(|a, b| {
            a.timestamp_ms
                .cmp(&b.timestamp_ms)
                .then_with(|| a.id.cmp(&b.id))
        });

        struct AlarmCycle {
            tag_id: i64,
            tag_name: String,
            category: String,
            came_ts: i64,
            last_ts: i64,
            active: bool,
            acked: bool,
            ack_ts: Option<i64>,
            ack_user: Option<String>,
            message: String,
        }

        let mut per_tag: HashMap<i64, AlarmCycle> = HashMap::new();

        for e in chronological_entries {
            match e.event_type.as_str() {
                "came" => {
                    per_tag.insert(
                        e.tag_id,
                        AlarmCycle {
                            tag_id: e.tag_id,
                            tag_name: e.tag_name,
                            category: e.category,
                            came_ts: e.timestamp_ms,
                            last_ts: e.timestamp_ms,
                            active: true,
                            acked: false,
                            ack_ts: None,
                            ack_user: None,
                            message: e.message,
                        },
                    );
                }
                "went" => {
                    if let Some(cycle) = per_tag.get_mut(&e.tag_id) {
                        cycle.active = false;
                        cycle.last_ts = e.timestamp_ms;
                    }
                }
                "ack" => {
                    if let Some(cycle) = per_tag.get_mut(&e.tag_id) {
                        if cycle.active {
                            cycle.acked = true;
                            cycle.ack_ts = Some(e.timestamp_ms);
                            cycle.ack_user = e.username;
                            cycle.last_ts = e.timestamp_ms;
                        }
                    }
                }
                _ => {}
            }
        }

        let active_tag_ids: Vec<i64> = per_tag
            .iter()
            .filter_map(|(&tag_id, cycle)| cycle.active.then_some(tag_id))
            .collect();
        let mut node_ids = HashMap::with_capacity(active_tag_ids.len());
        for chunk in active_tag_ids.chunks(500) {
            let mut query_builder =
                QueryBuilder::<Sqlite>::new("SELECT id, node_id FROM tags WHERE id IN (");
            {
                let mut separated = query_builder.separated(", ");
                for tag_id in chunk {
                    separated.push_bind(tag_id);
                }
            }
            query_builder.push(")");

            match query_builder
                .build_query_as::<(i64, String)>()
                .fetch_all(&self.config_pool)
                .await
            {
                Ok(rows) => node_ids.extend(rows),
                Err(err) => {
                    cacheable = false;
                    tracing::warn!(
                        "Metadaten aktiver Alarm-Tags konnten nicht geladen werden: {err:?}"
                    );
                }
            }
        }

        let mut active_list: Vec<ActiveAlarmDto> = Vec::new();
        for c in per_tag.into_values().filter(|c| c.active) {
            active_list.push(ActiveAlarmDto {
                tag_id: c.tag_id,
                tag_name: c.tag_name,
                node_id: node_ids.remove(&c.tag_id),
                category: c.category,
                came_timestamp_ms: c.came_ts,
                last_timestamp_ms: c.last_ts,
                acknowledged: c.acked,
                ack_timestamp_ms: c.ack_ts,
                ack_username: c.ack_user,
                message: c.message,
            });
        }
        active_list.sort_by_key(|alarm| std::cmp::Reverse(alarm.came_timestamp_ms));
        Ok((active_list, cacheable))
    }

    /// Fragt Sollwertänderungen über mehrere Tagesdatenbanken hinweg ab.
    pub async fn query_setpoint_change_logs(
        &self,
        name_filter: Option<&str>,
        start_ms: Option<i64>,
        end_ms: Option<i64>,
    ) -> Result<Vec<SetpointChangeLogEntry>> {
        let mut dates = self.list_available_daily_dates()?;
        if let Some(s_ms) = start_ms {
            if let Some(dt) = DateTime::from_timestamp_millis(s_ms) {
                dates.retain(|d| *d >= dt.date_naive());
            }
        }
        if let Some(e_ms) = end_ms {
            if let Some(dt) = DateTime::from_timestamp_millis(e_ms) {
                dates.retain(|d| *d <= dt.date_naive());
            }
        }

        let needle = name_filter
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase());

        let mut all = Vec::new();
        for date in dates {
            let (pool, _) = self.open_daily_pool_internal(date).await?;
            let Ok(day_rows) = sqlx::query_as::<_, SetpointChangeLogEntry>(
                "SELECT id, timestamp_ms, tag_id, tag_name, old_value, new_value, unit, username, source
                 FROM setpoint_change_logs
                 ORDER BY timestamp_ms DESC, id DESC",
            )
            .fetch_all(&pool)
            .await
            else {
                continue;
            };

            for r in day_rows {
                if let Some(ts_min) = start_ms {
                    if r.timestamp_ms < ts_min {
                        continue;
                    }
                }
                if let Some(ts_max) = end_ms {
                    if r.timestamp_ms > ts_max {
                        continue;
                    }
                }
                if let Some(ref q) = needle {
                    if !r.tag_name.to_ascii_lowercase().contains(q)
                        && !r
                            .username
                            .as_deref()
                            .unwrap_or("")
                            .to_ascii_lowercase()
                            .contains(q)
                    {
                        continue;
                    }
                }
                all.push(r);
            }
        }

        all.sort_by(|a, b| {
            b.timestamp_ms
                .cmp(&a.timestamp_ms)
                .then_with(|| b.id.cmp(&a.id))
        });
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;
    use std::{
        collections::HashMap,
        sync::{atomic::AtomicU64, Arc},
        time::{SystemTime, UNIX_EPOCH},
    };
    use tokio::sync::{Mutex, RwLock};

    #[tokio::test]
    async fn active_alarm_cache_reuses_results_and_invalidates_after_alarm_write() {
        let unique_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let data_dir = std::env::temp_dir().join(format!(
            "s7_opcua_logger_active_alarm_cache_{}_{}",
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
            data_dir,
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

        let date = Utc::now().date_naive();
        let (daily_pool, _) = db.open_daily_pool_internal(date).await.unwrap();
        db.ensure_daily_log_schema(&daily_pool).await.unwrap();

        let timestamp_ms = Utc::now().timestamp_millis();
        db.write_alarm_event_logs_to_pool(
            &daily_pool,
            &[AlarmEventLogEntry {
                id: 0,
                timestamp_ms,
                tag_id: 1,
                tag_name: "Test Counter".to_string(),
                category: "alarm_p1".to_string(),
                event_type: "came".to_string(),
                username: None,
                message: "Alarm triggered".to_string(),
            }],
        )
        .await
        .unwrap();

        let first = db.cached_active_alarms().await.unwrap();
        let second = db.cached_active_alarms().await.unwrap();
        assert_eq!(first.len(), 1);
        assert!(Arc::ptr_eq(&first, &second));
        let (filtered, has_active_alarms) = db
            .query_active_alarms_with_status(Some("alarm_p2"), None)
            .await
            .unwrap();
        assert!(filtered.is_empty());
        assert!(has_active_alarms);

        db.write_alarm_event_logs_to_pool(
            &daily_pool,
            &[AlarmEventLogEntry {
                id: 0,
                timestamp_ms: timestamp_ms + 1,
                tag_id: 1,
                tag_name: "Test Counter".to_string(),
                category: "alarm_p1".to_string(),
                event_type: "went".to_string(),
                username: None,
                message: "Alarm cleared".to_string(),
            }],
        )
        .await
        .unwrap();

        let after_write = db.cached_active_alarms().await.unwrap();
        assert!(after_write.is_empty());
        assert!(!Arc::ptr_eq(&second, &after_write));
        let (_, has_active_alarms) = db
            .query_active_alarms_with_status(None, None)
            .await
            .unwrap();
        assert!(!has_active_alarms);

        db.shutdown_and_checkpoint().await;
        std::fs::remove_dir_all(&db.data_dir).unwrap();
    }
}
