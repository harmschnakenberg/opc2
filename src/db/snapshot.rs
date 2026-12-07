use super::DatabaseManager;
use crate::models::TagConfig;
use anyhow::Result;
use chrono::{NaiveDate, Utc};
use sqlx::SqlitePool;

impl DatabaseManager {
    /// Erstellt die Snapshot-Tabellen für SPS- und Tag-Konfiguration in einer Tagesdatenbank.
    async fn create_config_snapshot_tables(&self, daily_pool: &SqlitePool) -> Result<()> {
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS config_snapshot_meta (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                snapshot_date TEXT NOT NULL,
                captured_at_ms INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS config_snapshot_plcs (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                endpoint_url TEXT NOT NULL,
                security_policy TEXT NOT NULL,
                message_mode TEXT NOT NULL,
                username TEXT,
                password TEXT
            );
            CREATE TABLE IF NOT EXISTS config_snapshot_tags (
                id INTEGER PRIMARY KEY,
                plc_id INTEGER NOT NULL,
                name TEXT NOT NULL,
                node_id TEXT NOT NULL,
                data_type TEXT NOT NULL,
                deadband REAL NOT NULL,
                sampling_interval_ms INTEGER NOT NULL
            );",
        )
        .execute(daily_pool)
        .await?;

        Ok(())
    }

    /// Schreibt einen vollständigen Konfigurations-Snapshot (`plcs` und `tags`) aus `config_pool`
    /// in eine neu angelegte Tagesdatenbank.
    pub(super) async fn write_config_snapshot(
        &self,
        daily_pool: &SqlitePool,
        date: NaiveDate,
    ) -> Result<()> {
        self.create_config_snapshot_tables(daily_pool).await?;

        let plcs = self.get_all_plcs().await?;
        let tags: Vec<TagConfig> = sqlx::query_as::<_, TagConfig>("SELECT * FROM tags")
            .fetch_all(&self.config_pool)
            .await?;

        let snapshot_date = date.format("%Y-%m-%d").to_string();
        let captured_at_ms = Utc::now().timestamp_millis();

        let mut tx = daily_pool.begin().await?;

        sqlx::query(
            "INSERT OR REPLACE INTO config_snapshot_meta (id, snapshot_date, captured_at_ms)
             VALUES (1, ?, ?)",
        )
        .bind(&snapshot_date)
        .bind(captured_at_ms)
        .execute(&mut *tx)
        .await?;

        for plc in plcs {
            sqlx::query(
                "INSERT OR REPLACE INTO config_snapshot_plcs
                 (id, name, endpoint_url, security_policy, message_mode, username, password)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(plc.id)
            .bind(&plc.name)
            .bind(&plc.endpoint_url)
            .bind(&plc.security_policy)
            .bind(&plc.message_mode)
            .bind(&plc.username)
            .bind(&plc.password)
            .execute(&mut *tx)
            .await?;
        }

        for tag in tags {
            sqlx::query(
                "INSERT OR REPLACE INTO config_snapshot_tags
                 (id, plc_id, name, node_id, data_type, deadband, sampling_interval_ms)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(tag.id)
            .bind(tag.plc_id)
            .bind(&tag.name)
            .bind(&tag.node_id)
            .bind(tag.data_type)
            .bind(tag.deadband)
            .bind(tag.sampling_interval_ms)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }
}
