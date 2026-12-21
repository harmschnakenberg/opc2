use super::ApiState;
use anyhow::Result;
use axum::http::HeaderValue;
use axum::{
    body::Bytes,
    extract::State,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};

use rcgen::{CertificateParams, DnType, KeyPair, SanType};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use tracing::info;

/// Standard-PKI-Verzeichnis des OPC-UA-Clients.
const PKI_DIR: &str = "./pki";
/// Maximale Dateigröße für hochgeladene OPC-UA-Zertifikate (64 KB).
const MAX_CERT_BYTES: usize = 64 * 1024;

/// Antwort nach erfolgreichem Upload eines OPC-UA-Server-Zertifikats.
#[derive(Serialize)]
struct CertUploadResponse {
    status: &'static str,
    saved_to: String,
    reload_generation: u64,
}

/// Eintrag für ein im PKI-Ordner abgelehntes Zertifikat.
#[derive(Serialize)]
struct RejectedCertEntry {
    file_name: String,
    path: String,
    size_bytes: u64,
    modified_ms: Option<i64>,
    content_base64: String,
}

/// Antwort mit Metadaten und SHA-256-Fingerprint des öffentlichen HTTPS-Zertifikats.
#[derive(Serialize)]
struct TlsCertInfoResponse {
    filename: String,
    sha256_fingerprint: String,
    size_bytes: usize,
}

/// Kodiert Byte-Slices verlustfrei in Base64 ohne externe Crate-Abhängigkeit.
fn encode_base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);

    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }

    out
}

/// Listet alle abgelehnten Zertifikate aus `./pki/rejected` auf (`GET /api/certs/rejected`).
pub(super) async fn list_rejected_certs() -> Response {
    let rejected_dir = PathBuf::from(PKI_DIR).join("rejected");
    if !rejected_dir.exists() {
        return Json(Vec::<RejectedCertEntry>::new()).into_response();
    }

    let mut entries = match tokio::fs::read_dir(&rejected_dir).await {
        Ok(dir) => dir,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    let mut result = Vec::new();
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }

        let meta = match tokio::fs::metadata(&path).await {
            Ok(m) => m,
            Err(_) => continue,
        };
        let bytes = match tokio::fs::read(&path).await {
            Ok(b) => b,
            Err(_) => continue,
        };

        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64);

        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown.der")
            .to_string();

        result.push(RejectedCertEntry {
            file_name,
            path: path.display().to_string(),
            size_bytes: meta.len(),
            modified_ms,
            content_base64: encode_base64(&bytes),
        });
    }

    result.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    Json(result).into_response()
}

/// Ermittelt den Pfad des eigenen Client-Zertifikats, falls vorhanden.
fn find_own_client_cert(pki_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        pki_dir.join("own").join("cert.der"),
        pki_dir.join("cert.der"),
    ];
    candidates.into_iter().find(|p| p.exists())
}

/// Ermittelt den Zielpfad für das vertrauenswürdige Server-Zertifikat.
fn resolve_trusted_server_cert_path(pki_dir: &Path) -> PathBuf {
    let trusted_dir = pki_dir.join("trusted");
    trusted_dir.join("server_cert.der")
}

/// Lädt das eigene OPC-UA-Client-Zertifikat herunter (`GET /api/certs/client`).
pub(super) async fn download_client_cert() -> Response {
    let pki_dir = PathBuf::from(PKI_DIR);
    let Some(cert_path) = find_own_client_cert(&pki_dir) else {
        return (
            StatusCode::NOT_FOUND,
            "Eigenes Client-Zertifikat wurde noch nicht erzeugt.",
        )
            .into_response();
    };

    match tokio::fs::read(&cert_path).await {
        Ok(bytes) => (
            [
                (header::CONTENT_TYPE, "application/x-x509-ca-cert"),
                (
                    header::CONTENT_DISPOSITION,
                    "attachment; filename=\"client_cert.der\"",
                ),
            ],
            bytes,
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Speichert ein hochgeladenes OPC-UA-Server-Zertifikat im Trust-Store (`POST /api/certs/server`).
pub(super) async fn upload_server_cert(State(state): State<ApiState>, body: Bytes) -> Response {
    if body.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            "Zertifikatsdaten dürfen nicht leer sein.",
        )
            .into_response();
    }
    if body.len() > MAX_CERT_BYTES {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            "Zertifikat überschreitet die Maximalgröße von 64 KB.",
        )
            .into_response();
    }

    let pki_dir = PathBuf::from(PKI_DIR);
    let target_path = resolve_trusted_server_cert_path(&pki_dir);

    if let Some(parent) = target_path.parent() {
        if let Err(e) = tokio::fs::create_dir_all(parent).await {
            return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
        }
    }

    if let Err(e) = tokio::fs::write(&target_path, &body).await {
        return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
    }

    let reload_generation = state.trigger_reload();

    (
        StatusCode::CREATED,
        Json(CertUploadResponse {
            status: "server_cert_trusted",
            saved_to: target_path.display().to_string(),
            reload_generation,
        }),
    )
        .into_response()
}

/// Verschiebt ein abgelehntes Server-Zertifikat von `./pki/rejected` nach `./pki/trusted`
/// (`POST /api/certs/rejected/:file_name/trust`).
pub(super) async fn trust_rejected_cert(
    State(state): State<ApiState>,
    axum::extract::Path(file_name): axum::extract::Path<String>,
) -> Response {
    // Path-Traversal verhindern: nur reine Dateinamen ohne Pfadtrenner erlauben
    if file_name.contains('/') || file_name.contains('\\') || file_name.contains("..") {
        return (StatusCode::BAD_REQUEST, "Ungültiger Dateiname.").into_response();
    }

    let pki_dir = PathBuf::from(PKI_DIR);
    let src_path = pki_dir.join("rejected").join(&file_name);
    if !src_path.is_file() {
        return (
            StatusCode::NOT_FOUND,
            format!("Abgelehntes Zertifikat '{}' nicht gefunden.", file_name),
        )
            .into_response();
    }

    let trusted_dir = pki_dir.join("trusted");
    if let Err(e) = tokio::fs::create_dir_all(&trusted_dir).await {
        return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
    }

    let dst_path = trusted_dir.join(&file_name);
    if let Err(e) = tokio::fs::rename(&src_path, &dst_path).await {
        return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
    }

    let reload_generation = state.trigger_reload();

    (
        StatusCode::OK,
        Json(CertUploadResponse {
            status: "rejected_cert_trusted",
            saved_to: dst_path.display().to_string(),
            reload_generation,
        }),
    )
        .into_response()
}

fn format_sha256_colon_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    digest
        .iter()
        .map(|b| format!("{:02X}", b))
        .collect::<Vec<_>>()
        .join(":")
}

/// Erzeugt ein selbstsigniertes TLS-Zertifikat (HTTPS) und einen privaten Schlüssel im PEM-Format,
/// falls eine der beiden Dateien noch nicht existiert.
pub async fn ensure_tls_cert_and_key(
    cert_path: &str,
    key_path: &str,
    extra_sans: Option<&str>,
) -> Result<()> {
    let cert_p = Path::new(cert_path);
    let key_p = Path::new(key_path);

    if cert_p.exists() && key_p.exists() {
        return Ok(());
    }

    if let Some(parent) = cert_p.parent().filter(|p| !p.as_os_str().is_empty()) {
        tokio::fs::create_dir_all(parent).await?;
    }
    if let Some(parent) = key_p.parent().filter(|p| !p.as_os_str().is_empty()) {
        tokio::fs::create_dir_all(parent).await?;
    }

    let mut raw_entries = BTreeSet::from([
        "localhost".to_string(),
        "127.0.0.1".to_string(),
        "::1".to_string(),
    ]);

    if let Some(raw) = extra_sans {
        for token in raw.split(|c: char| c == ',' || c == ';' || c.is_whitespace()) {
            let trimmed = token.trim();
            if !trimmed.is_empty() {
                raw_entries.insert(trimmed.to_string());
            }
        }
    }

    let mut params = CertificateParams::new(Vec::new())?;
    params
        .distinguished_name
        .push(DnType::CommonName, "RustS7Logger HTTPS");

    for entry in raw_entries {
        if let Ok(ip) = entry.parse::<IpAddr>() {
            params.subject_alt_names.push(SanType::IpAddress(ip));
        } else if let Ok(dns) = entry.clone().try_into() {
            params.subject_alt_names.push(SanType::DnsName(dns));
        }
    }

    let key_pair = KeyPair::generate()?;
    let cert = params.self_signed(&key_pair)?;

    tokio::fs::write(cert_p, cert.pem().as_bytes()).await?;
    tokio::fs::write(key_p, key_pair.serialize_pem().as_bytes()).await?;

    info!(
        "Fehlendes TLS-Zertifikat automatisch erzeugt: '{}' und '{}'.",
        cert_p.display(),
        key_p.display()
    );
    Ok(())
}

/// Liefert Metadaten und SHA-256-Fingerprint des öffentlichen HTTPS-Zertifikats (`GET /api/certs/tls/info`).
pub(super) async fn get_tls_cert_info(State(state): State<ApiState>) -> Response {
    let bytes = match tokio::fs::read(&state.tls_cert_path).await {
        Ok(b) => b,
        Err(e) => {
            return (
                StatusCode::NOT_FOUND,
                format!("Öffentliches TLS-Zertifikat nicht gefunden: {e}"),
            )
                .into_response();
        }
    };

    let filename = state
        .tls_cert_path
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.contains('/') && !s.contains('\\'))
        .unwrap_or("cert.pem")
        .to_string();

    Json(TlsCertInfoResponse {
        filename,
        sha256_fingerprint: format_sha256_colon_hex(&bytes),
        size_bytes: bytes.len(),
    })
    .into_response()
}

/// Liefert ausschließlich das öffentliche HTTPS-Zertifikat als Download (`GET /api/certs/tls/download`).
pub(super) async fn download_tls_cert(State(state): State<ApiState>) -> Response {
    let bytes = match tokio::fs::read(&state.tls_cert_path).await {
        Ok(b) => b,
        Err(e) => {
            return (
                StatusCode::NOT_FOUND,
                format!("Öffentliches TLS-Zertifikat nicht gefunden: {e}"),
            )
                .into_response();
        }
    };

    let filename = state
        .tls_cert_path
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.contains('/') && !s.contains('\\'))
        .unwrap_or("cert.pem");

    let mut headers = header::HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/x-pem-file"),
    );
    if let Ok(cd) = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")) {
        headers.insert(header::CONTENT_DISPOSITION, cd);
    }
    headers.insert(
        header::HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, max-age=0"),
    );

    (StatusCode::OK, headers, bytes).into_response()
}
