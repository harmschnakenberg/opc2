use super::ApiState;
use crate::{
    db::DatabaseManager,
    models::{ApiDataPoint, ValueKind},
    svg_chart::{ChartSeries, ChartStyle, SvgChartGenerator},
};
use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{NaiveDate, TimeZone, Utc};
use serde::{Deserialize, Serialize};

/// Maximaler erlaubter Zeitraum für Historien-Abfragen (90 Tage in Millisekunden).
const MAX_HISTORY_RANGE_MS: i64 = 90 * 24 * 60 * 60 * 1000;
/// Maximale Anzahl an Tags pro Multi-Chart-Abfrage.
const MAX_MULTI_CHART_TAGS: usize = 12;
/// Standard-Chartbreite in Pixeln.
const DEFAULT_CHART_WIDTH: usize = 1200;
/// Standard-Charthöhe in Pixeln.
const DEFAULT_CHART_HEIGHT: usize = 400;

/// Query-Parameter für den Historien-Endpunkt (`/api/tags/:tag_id/history`).
#[derive(Deserialize)]
pub struct HistoryQuery {
    /// Startzeitpunkt in Millisekunden seit Unix-Epoch (UTC).
    pub start_ms: i64,
    /// Endzeitpunkt in Millisekunden seit Unix-Epoch (UTC).
    pub end_ms: i64,
    /// Ausgabeformat (`"json"` oder `"svg"`).
    #[serde(default = "default_format")]
    pub format: String,
    /// Optionaler Chart-Stil (`"line"`, `"step"` oder `"digital"`).
    pub style: Option<String>,
}

/// Query-Parameter für den Multi-Tag-Historien-Endpunkt (`/api/tags/history`).
#[derive(Deserialize)]
pub struct MultiHistoryQuery {
    /// Kommaseparierte Liste von Tag-IDs (z. B. `1,2,5`).
    pub tag_ids: String,
    /// Startzeitpunkt in Millisekunden seit Unix-Epoch (UTC).
    pub start_ms: i64,
    /// Endzeitpunkt in Millisekunden seit Unix-Epoch (UTC).
    pub end_ms: i64,
    /// Optionales Ausgabeformat (`"json"` liefert SVG und begrenzte Serienpunkte).
    pub format: Option<String>,
}

#[derive(Serialize)]
struct MultiHistoryResponse {
    svg: String,
    series: Vec<MultiHistorySeries>,
}

#[derive(Serialize)]
struct MultiHistorySeries {
    tag_id: i64,
    points: Vec<ApiDataPoint>,
}

/// Liefert das Standard-Ausgabeformat (`"json"`) für Historien-Abfragen.
fn default_format() -> String {
    "json".to_string()
}

/// Prüft, ob das angeforderte Zeitfenster gültig ist und `MAX_HISTORY_RANGE_MS` nicht überschreitet.
fn validate_time_range(start_ms: i64, end_ms: i64) -> Result<(), Response> {
    if end_ms <= start_ms || (end_ms - start_ms) > MAX_HISTORY_RANGE_MS {
        return Err((
            StatusCode::BAD_REQUEST,
            "Zeitraum ungültig oder größer als 90 Tage.",
        )
            .into_response());
    }
    Ok(())
}

/// Bestimmt den gewünschten Chart-Stil aus Query-Parameter oder Tag-Datentyp.
async fn resolve_chart_style(
    db: &DatabaseManager,
    tag_id: i64,
    requested_style: Option<&str>,
) -> ChartStyle {
    match requested_style {
        Some(s) if s.eq_ignore_ascii_case("digital") => ChartStyle::Digital,
        Some(s) if s.eq_ignore_ascii_case("step") => ChartStyle::Step,
        Some(s) if s.eq_ignore_ascii_case("line") => ChartStyle::Line,
        _ => {
            let kind = db
                .get_tag_value_kind(tag_id)
                .await
                .unwrap_or(ValueKind::Real);
            ChartStyle::from_value_kind(kind)
        }
    }
}

/// Parst eine kommaseparierte Liste von Tag-IDs und entfernt Duplikate unter Beibehaltung der Reihenfolge.
fn parse_tag_ids(raw: &str) -> Result<Vec<i64>, &'static str> {
    let mut ids = Vec::new();
    for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let id = part
            .parse::<i64>()
            .map_err(|_| "Ungültige Tag-ID in tag_ids.")?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }

    if ids.is_empty() {
        return Err("Mindestens eine gültige Tag-ID in tag_ids erforderlich.");
    }
    if ids.len() > MAX_MULTI_CHART_TAGS {
        return Err("Maximal 12 Tag-IDs pro Multi-Chart erlaubt.");
    }

    Ok(ids)
}

/// Sammelt alle Tagesdaten im Bereich `[start_ms, end_ms]` (inklusive).
fn collect_dates_in_range(start_ms: i64, end_ms: i64) -> Vec<NaiveDate> {
    /*
    start_ms und end_ms kommen bereits als UTC-Epoch-Millisekunden an.
    Wenn eine lokale Tagesgrenze in der Nacht nah an UTC liegt,
    könnte man dates optional einen Tag vor start_dt beginnen lassen
    */

    let Some(start_dt) = Utc.timestamp_millis_opt(start_ms).single() else {
        return Vec::new();
    };
    let Some(end_dt) = Utc.timestamp_millis_opt(end_ms).single() else {
        return Vec::new();
    };

    let mut dates = Vec::new();
    let mut current = start_dt.date_naive();
    let end = end_dt.date_naive();

    while current <= end {
        dates.push(current);
        let Some(next) = current.succ_opt() else {
            break;
        };
        current = next;
    }

    dates
}

/// Lädt alle angeforderten Tag-Reihen samt Metadaten (inkl. Snapshot-Fallback) für das Multi-SVG-Chart.
async fn load_series_data(
    db: &DatabaseManager,
    tag_ids: &[i64],
    start_ms: i64,
    end_ms: i64,
) -> anyhow::Result<Vec<(i64, String, ChartStyle, Vec<ApiDataPoint>)>> {
    let candidate_dates = collect_dates_in_range(start_ms, end_ms);
    let mut loaded = Vec::with_capacity(tag_ids.len());

    for &tag_id in tag_ids {
        let Some((name, kind)) = db
            .resolve_tag_meta_with_snapshot(tag_id, &candidate_dates)
            .await?
        else {
            continue;
        };
        let points = db.query_history(tag_id, start_ms, end_ms).await?;
        let style = ChartStyle::from_value_kind(kind);
        loaded.push((tag_id, name, style, points));
    }

    Ok(loaded)
}

/// Berechnet eine lesbare Schrittweite für ca. `target_ticks` Unterteilungen.
fn nice_step(span: f64, target_ticks: usize) -> f64 {
    if !span.is_finite() || span <= 0.0 {
        return 1.0;
    }
    let raw = span / (target_ticks.max(2) as f64);
    let mag = 10_f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let nice = if norm <= 1.0 {
        1.0
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 2.5 {
        2.5
    } else if norm <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * mag
}

/// Formatiert einen Y-Achsenwert kompakt ohne überflüssige Nachkommastellen.
fn format_axis_val(v: f64, step: f64) -> String {
    if v.abs() < 1e-12 {
        return "0".to_string();
    }
    let decimals = if step >= 1.0 {
        0
    } else {
        (-step.log10().floor()).clamp(0.0, 4.0) as usize
    };
    format!("{:.prec$}", v, prec = decimals)
}

/// Erzeugt horizontale Hilfslinien und Y-Achsen-Beschriftungen für den Plot-Bereich.
pub fn render_y_axis_grid(
    svg: &mut String,
    min_val: f64,
    max_val: f64,
    pad_left: f64,
    plot_width: f64,
    pad_top: f64,
    plot_height: f64,
) {
    let span = (max_val - min_val).max(1e-9);
    let step = nice_step(span, 5);
    let first_tick = (min_val / step).ceil() * step;

    let mut tick = first_tick;
    let mut guard = 0;
    while tick <= max_val + step * 1e-6 && guard < 32 {
        let ratio = ((tick - min_val) / span).clamp(0.0, 1.0);
        let y = pad_top + plot_height * (1.0 - ratio);
        let label = format_axis_val(tick, step);

        // Horizontale Hilfslinie im Diagrammhintergrund
        svg.push_str(&format!(
            r##"<line x1="{x1:.1}" y1="{y:.1}" x2="{x2:.1}" y2="{y:.1}" stroke="#334155" stroke-width="1" stroke-dasharray="3,3" />"##,
            x1 = pad_left,
            x2 = pad_left + plot_width,
            y = y
        ));

        // Y-Achsen-Beschriftung links neben dem Plot
        svg.push_str(&format!(
            r##"<text x="{x:.1}" y="{y:.1}" text-anchor="end" dominant-baseline="middle" fill="#94a3b8" font-family="monospace" font-size="11">{label}</text>"##,
            x = pad_left - 8.0,
            y = y,
            label = label
        ));

        tick += step;
        guard += 1;
    }
}

/// Liefert Historienwerte eines Tags wahlweise als JSON oder als SVG-Chart.
pub(super) async fn get_tag_history(
    State(state): State<ApiState>,
    Path(tag_id): Path<i64>,
    Query(params): Query<HistoryQuery>,
) -> Response {
    if let Err(resp) = validate_time_range(params.start_ms, params.end_ms) {
        return resp;
    }

    match state
        .db
        .query_history(tag_id, params.start_ms, params.end_ms)
        .await
    {
        Ok(data) => {
            if params.format.eq_ignore_ascii_case("svg") {
                let style = resolve_chart_style(&state.db, tag_id, params.style.as_deref()).await;
                let label = state
                    .db
                    .get_tag_meta(tag_id)
                    .await
                    .ok()
                    .flatten()
                    .map(|(name, _)| name)
                    .unwrap_or_else(|| format!("Tag {}", tag_id));

                let svg = SvgChartGenerator::generate_single_chart(
                    &label,
                    &data,
                    params.start_ms,
                    params.end_ms,
                    DEFAULT_CHART_WIDTH,
                    DEFAULT_CHART_HEIGHT,
                    style,
                );
                ([(header::CONTENT_TYPE, "image/svg+xml")], svg).into_response()
            } else {
                Json(data).into_response()
            }
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Liefert mehrere Tag-Historien gemeinsam in einem SVG-Chart.
pub(super) async fn get_multi_tag_history(
    State(state): State<ApiState>,
    Query(params): Query<MultiHistoryQuery>,
) -> Response {
    if let Err(resp) = validate_time_range(params.start_ms, params.end_ms) {
        return resp;
    }

    let tag_ids = match parse_tag_ids(&params.tag_ids) {
        Ok(ids) => ids,
        Err(msg) => return (StatusCode::BAD_REQUEST, msg).into_response(),
    };

    match load_series_data(&state.db, &tag_ids, params.start_ms, params.end_ms).await {
        Ok(loaded) => {
            let series: Vec<ChartSeries<'_>> = loaded
                .iter()
                .map(|(_, label, style, data)| ChartSeries {
                    label,
                    data,
                    style: *style,
                    color: None,
                })
                .collect();

            if params
                .format
                .as_deref()
                .map(|format| format.eq_ignore_ascii_case("json"))
                .unwrap_or(false)
            {
                let (svg, sampled_data) = SvgChartGenerator::generate_multi_chart_with_sampled_data(
                    &series,
                    params.start_ms,
                    params.end_ms,
                    DEFAULT_CHART_WIDTH,
                    DEFAULT_CHART_HEIGHT,
                );
                let sampled_series = loaded
                    .iter()
                    .filter(|(_, _, _, points)| !points.is_empty())
                    .zip(sampled_data)
                    .map(|((tag_id, _, _, _), points)| MultiHistorySeries {
                        tag_id: *tag_id,
                        points,
                    })
                    .collect();

                return Json(MultiHistoryResponse {
                    svg,
                    series: sampled_series,
                })
                .into_response();
            }

            let svg = SvgChartGenerator::generate_multi_chart(
                &series,
                params.start_ms,
                params.end_ms,
                DEFAULT_CHART_WIDTH,
                DEFAULT_CHART_HEIGHT,
            );
            ([(header::CONTENT_TYPE, "image/svg+xml")], svg).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}
