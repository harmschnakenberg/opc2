mod api;
//mod certs;
mod db;
mod models;
mod notifications;
mod opcua_worker;
mod svg_chart;
mod ui;

use crate::api::certs::ensure_tls_cert_and_key;
use crate::{
    api::ApiState, db::DatabaseManager, notifications::NotificationStore, opcua_worker::OpcUaWorker,
};
use anyhow::Result;
use axum_server::tls_rustls::RustlsConfig;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

/// Bind-Adresse des HTTPS-/REST-Servers.
const HTTPS_BIND_ADDR: &str = "0.0.0.0:8443";
/// Pfad zur SQLite-Konfigurationsdatenbank.
const CONFIG_DB_PATH: &str = "config.sqlite";
/// Verzeichnis für tägliche Messwert-SQLite-Dateien.
const DAILY_DATA_DIR: &str = "./daily_data";
/// Puffergröße des Channels zwischen OPC-UA-Workern und Batch-Writer.
const DATA_CHANNEL_CAPACITY: usize = 10_000;
/// Pfad zum TLS-Zertifikat (PEM) für die API.
const TLS_CERT_PATH: &str = "./tls/cert.pem";
/// Pfad zum privaten TLS-Schlüssel (PEM) für die API.
const TLS_KEY_PATH: &str = "./tls/key.pem";

/// Startet Batch-Writer, OPC-UA-Supervisor und HTTP-API-Server.
#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let cancel_token = CancellationToken::new();

    let db_manager = DatabaseManager::new(CONFIG_DB_PATH, DAILY_DATA_DIR).await?;
    let cleanup_db = db_manager.clone();
    let cleanup_token = cancel_token.clone();
    let cleanup_handle: JoinHandle<()> = tokio::spawn(async move {
        // Session-Cleanup: beim Start und danach stündlich abgelaufene Sessions aus config.sqlite löschen
        let mut interval = tokio::time::interval(Duration::from_secs(60 * 60));
        loop {
            tokio::select! {
                _ = cleanup_token.cancelled() => break,
                _ = interval.tick() => {
                    if let Err(err) = cleanup_db.cleanup_expired_sessions().await {
                        warn!("Session-Cleanup fehlgeschlagen: {err:?}");
                    }
                }
            }
        }
    });

    let notifications = Arc::new(NotificationStore::new());
    let (tx, rx) = mpsc::channel(DATA_CHANNEL_CAPACITY);
    let (reload_tx, reload_rx) = watch::channel(0_u64);

    let writer_db = db_manager.clone();
    let writer_token = cancel_token.clone();
    let writer_handle: JoinHandle<()> = tokio::spawn(async move {
        writer_db.start_batch_writer(rx, writer_token).await;
    });

    let supervisor_db = db_manager.clone();
    let supervisor_notifications = notifications.clone();
    let supervisor_tx = tx.clone();
    let supervisor_token = cancel_token.clone();
    let supervisor_handle: JoinHandle<()> = tokio::spawn(async move {
        OpcUaWorker::run_supervisor(
            supervisor_db,
            supervisor_notifications,
            supervisor_tx,
            reload_rx,
            supervisor_token,
        )
        .await;
    });
    // Eigenen Sender in main() verwerfen, damit der mpsc-Channel nach dem Stoppen der Worker schließt
    drop(tx);

    let api_state = ApiState {
        db: db_manager.clone(),
        notifications,
        reload_tx,
    };
    let app = api::create_router(api_state);
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    ensure_tls_cert_and_key(TLS_CERT_PATH, TLS_KEY_PATH).await?;
    let tls_config = RustlsConfig::from_pem_file(TLS_CERT_PATH, TLS_KEY_PATH).await?;
    let addr: SocketAddr = HTTPS_BIND_ADDR.parse()?;
    info!("HTTPS API Server läuft auf https://{}", addr);

    let handle = axum_server::Handle::new();
    let shutdown_handle = handle.clone();

    let server_task: JoinHandle<Result<()>> = tokio::spawn(async move {
        axum_server::bind_rustls(addr, tls_config)
            .handle(shutdown_handle)
            .serve(app.into_make_service())
            .await?;
        Ok(())
    });

    tokio::select! {
        _ = wait_for_shutdown_signal() => {
            handle.graceful_shutdown(Some(Duration::from_secs(5)));
        }
        res = server_task => {
            if let Err(err) = res {
                warn!("Server-Task beendet mit Fehler: {err:?}");
            }
        }
    }

    // 1. Worker und Cleanup-Task stoppen, bevor die Datenbank-Pools geschlossen werden
    cancel_token.cancel();

    let _ = tokio::time::timeout(Duration::from_secs(5), async {
        let _ = tokio::join!(supervisor_handle, writer_handle, cleanup_handle);
    })
    .await;

    // 2. WAL-Checkpoint (TRUNCATE) ausführen und alle SQLite-Pools schließen
    db_manager.shutdown_and_checkpoint().await;

    Ok(())
}

async fn wait_for_shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            warn!("Fehler beim Warten auf Ctrl+C: {err:?}");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut sigterm) = signal(SignalKind::terminate()) {
            sigterm.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => info!("SIGINT (Ctrl+C) empfangen – starte sauberes Herunterfahren."),
        _ = terminate => info!("SIGTERM empfangen – starte sauberes Herunterfahren."),
    }
}

/*
 * Diese Funktion ist nur für die Syntaxhervorhebung in VSCode gedacht.
 * Sie wird nirgendwo aufgerufen und kann ignoriert werden.
 */ /*
fn syntax_higligthed_extension() {

    
 let page_script = r##"//js
        const metaUsername = document.getElementById("metaUsername");
    "##;

    let page_html = r##"<!-- html -->
        <div class="container">
            <h1 id="metaUsername">Hallo Welt</h1>
        </div>
    "##;

    let page_css = r##"/* css */
        .container {
            background-color: #1f1f1f;
            color: white;
        }
    "##;

}
*/