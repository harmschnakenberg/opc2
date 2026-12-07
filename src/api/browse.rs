use super::ApiState;
use crate::{models::PlcConfig, opcua_worker::OpcUaWorker};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct BrowseQuery {
    /// Optionale Start-Node-ID (Standard im Worker: `i=85` / `Objects`).
    pub node_id: Option<String>,
}

/// Durchsucht den OPC-UA-Adressraum der angegebenen SPS ab `node_id`.
pub(super) async fn browse_plc_nodes(
    State(state): State<ApiState>,
    Path(plc_id): Path<i64>,
    Query(query): Query<BrowseQuery>,
) -> Response {
    let plc = match sqlx::query_as::<_, PlcConfig>("SELECT * FROM plcs WHERE id = ?")
        .bind(plc_id)
        .fetch_optional(&state.db.config_pool)
        .await
    {
        Ok(Some(p)) => p,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                format!("SPS mit id={} nicht gefunden.", plc_id),
            )
                .into_response();
        }
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    match OpcUaWorker::browse_nodes(&plc, query.node_id.as_deref()).await {
        Ok(nodes) => Json(nodes).into_response(),
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            format!("OPC-UA Browse fehlgeschlagen: {e}"),
        )
            .into_response(),
    }
}
