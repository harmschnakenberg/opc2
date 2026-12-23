mod auth;
mod batch_writer;
mod history_query;
mod seed_lookback;
mod snapshot;

use crate::models::{
    LiveTagValue, LogCategory, PlcConfig, SetpointItemConfig, SetpointViewConfig, TagConfig,
    ValueKind,
};

use crate::db::batch_writer::PendingUiSetpointWrite;
use anyhow::Result;
pub use auth::{AuthUser, SESSION_TTL_MS};
use chrono::NaiveDate;
use sqlx::{sqlite::SqliteConnectOptions, Executor, SqlitePool};
use std::sync::atomic::AtomicU64;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{collections::HashMap, path::PathBuf, str::FromStr, sync::Arc};
use tokio::sync::{Mutex, RwLock};
use tracing::info;

/// Standard-Deadband, falls kein gültiger Wert konfiguriert wurde.
pub(super) const DEFAULT_DEADBAND: f64 = 0.1;

#[derive(Debug, Clone)]
pub(super) struct DashboardLease {
    pub expires_at_ms: i64,
    pub tag_ids: Vec<i64>,
}

/// Merkt sich pro Tag den zuletzt geschriebenen und zuletzt gesehenen Wert (`f64`).
#[derive(Debug, Clone, Copy)]
pub(super) struct TagFilterState {
    pub last_written_val: f64,
    pub last_seen_val: f64,
}

/// Verwaltet Konfigurations- und Tages-SQLite-Pools sowie gepuffertes Batch-Schreiben.
pub struct DatabaseManager {
    /// Verbindungspool zur zentralen Konfigurationsdatenbank.
    pub config_pool: SqlitePool,
    pub(super) data_dir: PathBuf,
    pub(super) daily_pools: RwLock<HashMap<String, SqlitePool>>,
    pub(super) tag_states: RwLock<HashMap<i64, TagFilterState>>,
    pub(super) live_values: RwLock<HashMap<i64, LiveTagValue>>,
    pub(super) dashboard_leases: RwLock<HashMap<String, DashboardLease>>,
    pub(super) alarm_armed_states: RwLock<HashMap<i64, bool>>,
    pub(super) pending_ui_writes: RwLock<HashMap<i64, PendingUiSetpointWrite>>,
    pub(super) active_alarm_cache: RwLock<Option<(u64, Arc<Vec<history_query::ActiveAlarmDto>>)>>,
    pub(super) active_alarm_cache_refresh: Mutex<()>,
    pub(super) active_alarm_generation: AtomicU64,
}

impl DatabaseManager {
    /// Initialisiert Verzeichnisse, Konfigurationsdatenbank, Schema und historische Tag-Zustände.
    pub async fn new(config_path: &str, data_dir: &str) -> Result<Arc<Self>> {
        let dir_path = PathBuf::from(data_dir);
        std::fs::create_dir_all(&dir_path)?;

        let config_pool = Self::connect_sqlite(config_path).await?;
        let manager = Arc::new(Self {
            config_pool,
            data_dir: dir_path,
            daily_pools: RwLock::new(HashMap::new()),
            tag_states: RwLock::new(HashMap::new()),
            live_values: RwLock::new(HashMap::new()),
            dashboard_leases: RwLock::new(HashMap::new()),
            alarm_armed_states: RwLock::new(HashMap::new()),
            pending_ui_writes: RwLock::new(HashMap::new()),
            active_alarm_cache: RwLock::new(None),
            active_alarm_cache_refresh: Mutex::new(()),
            active_alarm_generation: AtomicU64::new(0),
        });

        manager.init_config_schema().await?;
        manager.ensure_initial_admin().await?;
        manager.init_tag_states_from_history().await;
        Ok(manager)
    }

    pub(crate) fn invalidate_active_alarm_cache(&self) {
        self.active_alarm_generation
            .fetch_add(1, std::sync::atomic::Ordering::Release);
    }

    /// Führt auf allen bekannten SQLite-Pools (Konfiguration und Tagesdateien)
    /// einen `TRUNCATE`-WAL-Checkpoint aus und schließt die Verbindungspools sauber.
    pub async fn shutdown_and_checkpoint(&self) {
        info!("Starte WAL-Checkpoint (TRUNCATE) und Schließen der SQLite-Pools...");

        let daily_pools: Vec<(String, sqlx::SqlitePool)> = {
            let mut guard = self.daily_pools.write().await;
            guard
                .drain()
                .map(|(date, pool)| (date.to_string(), pool))
                .collect()
        };

        for (label, pool) in daily_pools {
            Self::checkpoint_and_close_pool(&format!("Tages-DB ({label})"), pool).await;
        }

        Self::checkpoint_and_close_pool("Config-DB", self.config_pool.clone()).await;

        info!("Alle SQLite-Pools wurden sauber geschlossen.");
    }

    pub(super) async fn checkpoint_and_close_pool(name: &str, pool: sqlx::SqlitePool) {
        if let Err(err) = pool.execute("PRAGMA wal_checkpoint(TRUNCATE);").await {
            tracing::warn!("WAL-Checkpoint für {name} fehlgeschlagen: {err:?}");
        }
        pool.close().await;
    }

    /// Baut einen konfigurierten SQLite-Pool mit WAL-Modus und Foreign-Key-Unterstützung auf.
    pub(super) async fn connect_sqlite(path: &str) -> Result<SqlitePool> {
        let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", path))?
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
            .synchronous(sqlx::sqlite::SqliteSynchronous::Normal);

        Ok(SqlitePool::connect_with(options).await?)
    }

    /// Erstellt die Protokoll-Tabellen in einer Tagesdatenbank (`data_YYYY-MM-DD.sqlite`).
    pub(super) async fn ensure_daily_log_schema(&self, pool: &SqlitePool) -> Result<()> {
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS alarm_event_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp_ms INTEGER NOT NULL,
                tag_id INTEGER NOT NULL,
                tag_name TEXT NOT NULL,
                category TEXT NOT NULL,
                event_type TEXT NOT NULL,
                username TEXT,
                message TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_alarm_event_ts ON alarm_event_logs(timestamp_ms);
            CREATE INDEX IF NOT EXISTS idx_alarm_event_tag ON alarm_event_logs(tag_id, timestamp_ms);

            CREATE TABLE IF NOT EXISTS setpoint_change_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp_ms INTEGER NOT NULL,
                tag_id INTEGER NOT NULL,
                tag_name TEXT NOT NULL,
                old_value REAL,
                new_value REAL NOT NULL,
                unit TEXT,
                username TEXT,
                source TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_sp_change_ts ON setpoint_change_logs(timestamp_ms);
            ",
        )
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Erstellt die Tabellen und führt Schema-Migrationen für bestehende Datenbanken aus.
    async fn init_config_schema(&self) -> Result<()> {
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS plcs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                endpoint_url TEXT NOT NULL DEFAULT 'opc.tcp://192.168.0.10:4840',
                security_policy TEXT NOT NULL DEFAULT 'Basic256Sha256',
                message_mode TEXT NOT NULL DEFAULT 'SignAndEncrypt',
                username TEXT,
                password TEXT,
                user_cert_path TEXT,
                user_private_key_path TEXT
            );

            CREATE TABLE IF NOT EXISTS tags (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                plc_id INTEGER NOT NULL,
                name TEXT NOT NULL,
                node_id TEXT NOT NULL,
                data_type TEXT NOT NULL DEFAULT 'real',
                unit TEXT,
                deadband REAL NOT NULL DEFAULT 0.1,
                sampling_interval_ms INTEGER NOT NULL DEFAULT 1000,
                log_enabled INTEGER NOT NULL DEFAULT 0,
                writable INTEGER NOT NULL DEFAULT 0,
                min_write_role TEXT,
                log_category TEXT NOT NULL DEFAULT 'none',
                FOREIGN KEY(plc_id) REFERENCES plcs(id) ON DELETE CASCADE
            );

            INSERT INTO plcs (name, endpoint_url)
                SELECT 'Dummy S7-1500', 'opc.tcp://WIN11RUST:48450' WHERE NOT EXISTS ( SELECT 1 FROM plcs WHERE endpoint_url = 'opc.tcp://WIN11RUST:48450' );
            INSERT INTO tags (plc_id, name, node_id, data_type)
                SELECT (SELECT id FROM plcs LIMIT 1), 'Test Counter', 'ns=2;s=Simulation.Dynamic.Counter', 'int' WHERE NOT EXISTS ( SELECT 1 FROM tags WHERE name = 'Test Counter');

            CREATE TABLE IF NOT EXISTS charts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                tag_ids_json TEXT NOT NULL DEFAULT '[]',
                default_range_hours INTEGER NOT NULL DEFAULT 8
            );
            CREATE TABLE IF NOT EXISTS dashboards (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                widgets_json TEXT NOT NULL DEFAULT '[]'
            );

            CREATE TABLE IF NOT EXISTS diagrams (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                schema_json TEXT NOT NULL DEFAULT '{}',
                updated_at_ms INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_diagrams_updated_at ON diagrams(updated_at_ms DESC);

            CREATE TABLE IF NOT EXISTS setpoint_views (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS setpoint_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                view_id INTEGER NOT NULL,
                description TEXT NOT NULL,
                actual_tag_id INTEGER NOT NULL,
                setpoint_tag_id INTEGER NOT NULL,
                min_val REAL NOT NULL,
                max_val REAL NOT NULL,
                sort_order INTEGER NOT NULL DEFAULT 0,
                FOREIGN KEY(view_id) REFERENCES setpoint_views(id) ON DELETE CASCADE,
                FOREIGN KEY(actual_tag_id) REFERENCES tags(id) ON DELETE CASCADE,
                FOREIGN KEY(setpoint_tag_id) REFERENCES tags(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS users (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                username TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL,
                role TEXT NOT NULL DEFAULT 'admin',
                created_at_ms INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS sessions (
                token_hash TEXT PRIMARY KEY,
                user_id INTEGER NOT NULL,
                expires_at_ms INTEGER NOT NULL,
                created_at_ms INTEGER NOT NULL,
                FOREIGN KEY(user_id) REFERENCES users(id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_sessions_expires_at ON sessions(expires_at_ms);
            ",
        )
        .execute(&self.config_pool)
        .await?;

        let _ = sqlx::query("ALTER TABLE plcs ADD COLUMN user_cert_path TEXT;")
            .execute(&self.config_pool)
            .await;
        let _ = sqlx::query("ALTER TABLE plcs ADD COLUMN user_private_key_path TEXT;")
            .execute(&self.config_pool)
            .await;
        let _ = sqlx::query("ALTER TABLE tags ADD COLUMN writable INTEGER NOT NULL DEFAULT 0;")
            .execute(&self.config_pool)
            .await;
        let _ = sqlx::query("ALTER TABLE tags ADD COLUMN min_write_role TEXT;")
            .execute(&self.config_pool)
            .await;
        let _ =
            sqlx::query("ALTER TABLE tags ADD COLUMN log_category TEXT NOT NULL DEFAULT 'none';")
                .execute(&self.config_pool)
                .await;

        Ok(())
    }

    /// Liefert die jüngsten Live-Werte aus dem Arbeitsspeicher für die angegebenen Tag-IDs.
    pub async fn get_live_values(&self, tag_ids: &[i64]) -> Vec<crate::models::LiveTagValue> {
        let guard = self.live_values.read().await;
        tag_ids
            .iter()
            .filter_map(|id| guard.get(id).cloned())
            .collect()
    }

    /// Liefert den Dateipfad zur Tagesdatenbank `data_YYYY-MM-DD.sqlite`.
    pub(super) fn daily_db_path(&self, date: NaiveDate) -> PathBuf {
        self.data_dir
            .join(format!("data_{}.sqlite", date.format("%Y-%m-%d")))
    }

    /// Ermittelt den `ValueKind` eines Tags anhand seiner ID.
    pub async fn get_tag_value_kind(&self, tag_id: i64) -> Result<ValueKind> {
        let data_type: Option<ValueKind> =
            sqlx::query_scalar("SELECT data_type FROM tags WHERE id = ?")
                .bind(tag_id)
                .fetch_optional(&self.config_pool)
                .await?;

        Ok(data_type.unwrap_or(ValueKind::Real))
    }

    /// Liefert den konfigurierten Namen und Datentyp (`ValueKind`) eines Tags.
    pub async fn get_tag_meta(&self, tag_id: i64) -> Result<Option<(String, ValueKind)>> {
        let row = sqlx::query_as::<_, (String, ValueKind)>(
            "SELECT name, data_type FROM tags WHERE id = ?",
        )
        .bind(tag_id)
        .fetch_optional(&self.config_pool)
        .await?;

        Ok(row)
    }

    /// Liefert einen einzelnen Tag anhand seiner ID.
    pub async fn get_tag_by_id(&self, tag_id: i64) -> Result<Option<TagConfig>> {
        Ok(
            sqlx::query_as::<_, TagConfig>("SELECT * FROM tags WHERE id = ?")
                .bind(tag_id)
                .fetch_optional(&self.config_pool)
                .await?,
        )
    }

    /// Liefert einen einzelnen SPS-Eintrag anhand seiner ID.
    pub async fn get_plc_by_id(&self, plc_id: i64) -> Result<Option<PlcConfig>> {
        Ok(
            sqlx::query_as::<_, PlcConfig>("SELECT * FROM plcs WHERE id = ?")
                .bind(plc_id)
                .fetch_optional(&self.config_pool)
                .await?,
        )
    }

    /// Liefert alle konfigurierten SPSen aus der Datenbank.
    pub async fn get_all_plcs(&self) -> Result<Vec<PlcConfig>> {
        Ok(sqlx::query_as::<_, PlcConfig>("SELECT * FROM plcs")
            .fetch_all(&self.config_pool)
            .await?)
    }

    /// Liefert alle Tags, die einer bestimmten SPS zugeordnet sind.
    pub async fn get_tags_for_plc(&self, plc_id: i64) -> Result<Vec<TagConfig>> {
        Ok(
            sqlx::query_as::<_, TagConfig>("SELECT * FROM tags WHERE plc_id = ? ORDER BY id ASC")
                .bind(plc_id)
                .fetch_all(&self.config_pool)
                .await?,
        )
    }

    /// Liefert alle Tags einer SPS, bei denen das Logging aktiviert ist (`log_enabled = 1`).
    pub async fn get_loggable_tags_for_plc(&self, plc_id: i64) -> Result<Vec<TagConfig>> {
        Ok(sqlx::query_as::<_, TagConfig>(
            "SELECT * FROM tags WHERE plc_id = ? AND log_enabled = 1 ORDER BY id ASC",
        )
        .bind(plc_id)
        .fetch_all(&self.config_pool)
        .await?)
    }

    /// Liefert alle gespeicherten Chart-Konfigurationen aus `config.sqlite`.
    pub async fn get_all_charts(&self) -> Result<Vec<crate::models::ChartConfig>> {
        Ok(sqlx::query_as::<_, crate::models::ChartConfig>(
            "SELECT id, title, tag_ids_json, default_range_hours FROM charts ORDER BY id ASC",
        )
        .fetch_all(&self.config_pool)
        .await?)
    }

    /// Liefert eine einzelne Chart-Konfiguration anhand ihrer ID.
    pub async fn get_chart_by_id(
        &self,
        chart_id: i64,
    ) -> Result<Option<crate::models::ChartConfig>> {
        Ok(sqlx::query_as::<_, crate::models::ChartConfig>(
            "SELECT id, title, tag_ids_json, default_range_hours FROM charts WHERE id = ?",
        )
        .bind(chart_id)
        .fetch_optional(&self.config_pool)
        .await?)
    }

    fn now_ms() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    pub async fn get_all_dashboards(&self) -> Result<Vec<crate::models::DashboardConfig>> {
        Ok(sqlx::query_as::<_, crate::models::DashboardConfig>(
            "SELECT id, title, widgets_json FROM dashboards ORDER BY id ASC",
        )
        .fetch_all(&self.config_pool)
        .await?)
    }

    pub async fn get_dashboard_by_id(
        &self,
        dashboard_id: i64,
    ) -> Result<Option<crate::models::DashboardConfig>> {
        Ok(sqlx::query_as::<_, crate::models::DashboardConfig>(
            "SELECT id, title, widgets_json FROM dashboards WHERE id = ?",
        )
        .bind(dashboard_id)
        .fetch_optional(&self.config_pool)
        .await?)
    }

    pub async fn get_all_setpoint_views(&self) -> Result<Vec<SetpointViewConfig>> {
        Ok(sqlx::query_as::<_, SetpointViewConfig>(
            "SELECT id, title FROM setpoint_views ORDER BY id ASC",
        )
        .fetch_all(&self.config_pool)
        .await?)
    }

    pub async fn get_setpoint_view_by_id(
        &self,
        view_id: i64,
    ) -> Result<Option<SetpointViewConfig>> {
        Ok(sqlx::query_as::<_, SetpointViewConfig>(
            "SELECT id, title FROM setpoint_views WHERE id = ?",
        )
        .bind(view_id)
        .fetch_optional(&self.config_pool)
        .await?)
    }

    pub async fn get_setpoint_items_for_view(
        &self,
        view_id: i64,
    ) -> Result<Vec<SetpointItemConfig>> {
        Ok(sqlx::query_as::<_, SetpointItemConfig>(
            "SELECT id, view_id, description, actual_tag_id, setpoint_tag_id, min_val, max_val, sort_order
             FROM setpoint_items
             WHERE view_id = ?
             ORDER BY sort_order ASC, id ASC",
        )
        .bind(view_id)
        .fetch_all(&self.config_pool)
        .await?)
    }

    pub async fn get_setpoint_item_by_id(
        &self,
        item_id: i64,
    ) -> Result<Option<SetpointItemConfig>> {
        Ok(sqlx::query_as::<_, SetpointItemConfig>(
            "SELECT id, view_id, description, actual_tag_id, setpoint_tag_id, min_val, max_val, sort_order
             FROM setpoint_items
             WHERE id = ?",
        )
        .bind(item_id)
        .fetch_optional(&self.config_pool)
        .await?)
    }

    /// Liefert alle Tags einer SPS, die geloggt werden, eine Protokoll-Kategorie (`alarm_*`/`event`)
    /// haben, schreibbar sind oder über eine aktive Dashboard-Lease abonniert sind.
    pub async fn get_subscribable_tags_for_plc(&self, plc_id: i64) -> Result<Vec<TagConfig>> {
        let all_plc_tags = self.get_tags_for_plc(plc_id).await?;
        let active_on_demand = self.active_on_demand_tag_ids().await;

        Ok(all_plc_tags
            .into_iter()
            .filter(|t| {
                t.log_enabled
                    || t.log_category != LogCategory::None
                    || t.writable
                    || active_on_demand.contains(&t.id)
            })
            .collect())
    }

    /// Liefert die Menge aller aktuell durch aktive Dashboard-Leases benötigten Tag-IDs.
    pub async fn active_on_demand_tag_ids(&self) -> std::collections::HashSet<i64> {
        let now = Self::now_ms();
        let mut guard = self.dashboard_leases.write().await;
        guard.retain(|_, lease| lease.expires_at_ms > now);

        let mut set = std::collections::HashSet::new();
        for lease in guard.values() {
            for &id in &lease.tag_ids {
                set.insert(id);
            }
        }
        set
    }

    /// Setzt oder verlängert eine Dashboard-Lease. Gibt `true` zurück, wenn sich die Menge
    /// der aktiven On-Demand-Tags geändert hat (damit der OPC-UA-Supervisor neu laden kann).
    pub async fn upsert_dashboard_lease(
        &self,
        lease_key: String,
        tag_ids: Vec<i64>,
        ttl_ms: i64,
    ) -> bool {
        let before = self.active_on_demand_tag_ids().await;
        let now = Self::now_ms();
        let mut guard = self.dashboard_leases.write().await;
        guard.retain(|_, lease| lease.expires_at_ms > now);
        guard.insert(
            lease_key,
            DashboardLease {
                expires_at_ms: now + ttl_ms,
                tag_ids,
            },
        );
        drop(guard);

        let after = self.active_on_demand_tag_ids().await;
        before != after
    }

    /// Entfernt eine Dashboard-Lease (z. B. beim Schließen des Tabs/Dashboards).
    /// Gibt `true` zurück, wenn sich die Menge der aktiven On-Demand-Tags geändert hat.
    pub async fn remove_dashboard_lease(&self, lease_key: &str) -> bool {
        let before = self.active_on_demand_tag_ids().await;
        let mut guard = self.dashboard_leases.write().await;
        guard.remove(lease_key);
        drop(guard);

        let after = self.active_on_demand_tag_ids().await;
        before != after
    }
}
