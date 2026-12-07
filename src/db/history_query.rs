use super::DatabaseManager;
use crate::models::{ApiDataPoint, TypedValue, ValueKind};
use anyhow::Result;
use chrono::{NaiveDate, TimeZone, Utc};

impl DatabaseManager {
    /// Liest Name und Datentyp eines Tags aus dem Konfigurations-Snapshot einer Tagesdatei.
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

    /// Ermittelt Name und `ValueKind` eines Tags primär aus `config_pool` und fällt bei
    /// gelöschten Tags auf die Snapshots der angegebenen Tagesdatenbanken zurück.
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

    /// Ermittelt den `ValueKind` eines Tags für ein Zeitfenster inklusive Snapshot-Fallback.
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

    /// Liest Messwerte eines Tags aus einem einzelnen Tag im gewünschten Zeitfenster.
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

    /// Fragt typisierte Historienwerte für einen Tag über mehrere Tagesdateien hinweg ab.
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
}
