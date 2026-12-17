use super::DatabaseManager;
use crate::models::{
    AlarmEventLogEntry, ApiDataPoint, SetpointChangeLogEntry, TypedValue, ValueKind,
};
use anyhow::Result;
use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use serde::Serialize;
use std::collections::HashMap;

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
        let dates = self.list_available_daily_dates()?;
        let mut chronological_entries = Vec::new();

        for date in dates {
            let (pool, _) = self.open_daily_pool_internal(date).await?;
            if let Ok(rows) = sqlx::query_as::<_, AlarmEventLogEntry>(
                "SELECT id, timestamp_ms, tag_id, tag_name, category, event_type, username, message
                 FROM alarm_event_logs
                 WHERE category IN ('alarm_p1', 'alarm_p2')
                 ORDER BY timestamp_ms ASC, id ASC",
            )
            .fetch_all(&pool)
            .await
            {
                chronological_entries.extend(rows);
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

        let needle = name_filter
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase());

        let mut active_list: Vec<ActiveAlarmDto> = Vec::new();
        for c in per_tag.into_values().filter(|c| c.active) {
            let matches_cat = category_filter
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != "all")
                .map(|cat| c.category == cat)
                .unwrap_or(true);
            if !matches_cat {
                continue;
            }

            let matches_name = needle
                .as_ref()
                .map(|q| {
                    c.tag_name.to_ascii_lowercase().contains(q)
                        || c.message.to_ascii_lowercase().contains(q)
                        || c.ack_user
                            .as_deref()
                            .unwrap_or("")
                            .to_ascii_lowercase()
                            .contains(q)
                })
                .unwrap_or(true);
            if !matches_name {
                continue;
            }

            let node_id = self
                .get_tag_by_id(c.tag_id)
                .await
                .ok()
                .flatten()
                .map(|t| t.node_id);

            active_list.push(ActiveAlarmDto {
                tag_id: c.tag_id,
                tag_name: c.tag_name,
                node_id,
                category: c.category,
                came_timestamp_ms: c.came_ts,
                last_timestamp_ms: c.last_ts,
                acknowledged: c.acked,
                ack_timestamp_ms: c.ack_ts,
                ack_username: c.ack_user,
                message: c.message,
            });
        }
        active_list.sort_by(|a, b| b.came_timestamp_ms.cmp(&a.came_timestamp_ms));
        Ok(active_list)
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
