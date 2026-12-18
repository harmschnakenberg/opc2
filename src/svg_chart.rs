use crate::api::history::render_y_axis_grid;
use crate::models::{ApiDataPoint, ValueKind};
use chrono::{DateTime, Local};
use std::fmt::Write;

/// Darstellungsart des SVG-Pfads für eine Messreihe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartStyle {
    /// Direkte Verbindungslinien zwischen benachbarten Punkten (typisch für `Real`).
    Line,
    /// Treppenstufenförmige Darstellung (typisch für `Int`).
    Step,
    /// Gestapelte Digital-Spur unterhalb des analogen Plots (typisch für `Bool`).
    Digital,
}

impl ChartStyle {
    /// Bestimmt den Standard-Chart-Stil anhand des logischen Datentyps (`ValueKind`).
    pub fn from_value_kind(kind: ValueKind) -> Self {
        match kind {
            ValueKind::Real => Self::Line,
            ValueKind::Int => Self::Step,
            ValueKind::Bool => Self::Digital,
        }
    }
}

/// Beschreibt eine einzelne Messreihe innerhalb eines Multi-Series-SVG-Charts.
#[derive(Debug, Clone)]
pub struct ChartSeries<'a> {
    /// Anzeigename der Messreihe (z. B. Tag-Name).
    pub label: &'a str,
    /// Chronologisch sortierte Messpunkte der Reihe.
    pub data: &'a [ApiDataPoint],
    /// Linien-, Treppenstufen- oder Digital-Spur-Darstellung.
    pub style: ChartStyle,
    /// Optionale Hex-/CSS-Farbe; bei `None` wird eine Standardfarbe gewählt.
    pub color: Option<&'a str>,
}

/// Aufbereitete Serie nach LTTB-Downsampling und Farbzuweisung.
struct SampledSeries<'a> {
    label: String,
    style: ChartStyle,
    color: &'a str,
    points: Vec<ApiDataPoint>,
}

/// Geometrie- und Skalenparameter für analogen Plot, Digital-Spuren und Zeitachse.
#[derive(Debug, Clone, Copy)]
struct ChartLayout {
    svg_height: f64,
    left_pad: f64,
    top_pad: f64,
    plot_w: f64,
    analog_top: f64,
    analog_h: f64,
    digital_top: f64,
    lane_h: f64,
    lane_gap: f64,
    axis_y: f64,
    min_ts: f64,
    max_ts: f64,
    ts_range: f64,
    min_val: f64,
    max_val: f64,
    val_range: f64,
}

/// Farbpalette für mehrere Messreihen im dunklen Chart-Theme.
const SERIES_PALETTE: &[&str] = &[
    "#94e2d5", // Türkis
    "#f9e2af", // Gelb
    "#89b4fa", // Blau
    "#a6e3a1", // Grün
    "#f38ba8", // Rot/Rose
    "#cba6f7", // Lila
    "#c7c7c7", // Grau
    "#ff5ee4", // Magenta
];

/// Maximale Punktzahl pro Serie (Tag) nach dem LTTB-Downsampling.
const MAX_POINTS_PER_SERIES: usize = 2000;
/// Höhe einer einzelnen digitalen Spur in Pixeln.
const DIGITAL_LANE_HEIGHT: f64 = 26.0;
/// Abstand zwischen einzelnen digitalen Spuren in Pixeln.
const DIGITAL_LANE_GAP: f64 = 8.0;

/// Erzeugt SVG-Charts für einzelne oder mehrere Messreihen inklusive LTTB-Downsampling.
pub struct SvgChartGenerator;

impl SvgChartGenerator {
    /// Erzeugt ein SVG-Chart für eine einzelne Messreihe im Bereich `[start_ms, end_ms]`.
    pub fn generate_single_chart(
        label: &str,
        data: &[ApiDataPoint],
        start_ms: i64,
        end_ms: i64,
        width: usize,
        height: usize,
        style: ChartStyle,
    ) -> String {
        let series = [ChartSeries {
            label,
            data,
            style,
            color: None,
        }];
        Self::generate_multi_chart(&series, start_ms, end_ms, width, height)
    }

    /// Erzeugt ein SVG-Chart mit analogen Serien oben, Digital-Spuren unten und Zeitachse über `[start_ms, end_ms]`.
    pub fn generate_multi_chart(
        series_list: &[ChartSeries<'_>],
        start_ms: i64,
        end_ms: i64,
        width: usize,
        height: usize,
    ) -> String {
        Self::render_multi_chart(series_list, start_ms, end_ms, width, height).0
    }

    /// Generates an SVG chart and returns the same downsampled points used to render it.
    pub fn generate_multi_chart_with_sampled_data(
        series_list: &[ChartSeries<'_>],
        start_ms: i64,
        end_ms: i64,
        width: usize,
        height: usize,
    ) -> (String, Vec<Vec<ApiDataPoint>>) {
        let (svg, sampled) = Self::render_multi_chart(series_list, start_ms, end_ms, width, height);
        let sampled_data = sampled.into_iter().map(|series| series.points).collect();
        (svg, sampled_data)
    }

    fn render_multi_chart<'a>(
        series_list: &'a [ChartSeries<'a>],
        start_ms: i64,
        end_ms: i64,
        width: usize,
        height: usize,
    ) -> (String, Vec<SampledSeries<'a>>) {
        let non_empty: Vec<&ChartSeries<'_>> =
            series_list.iter().filter(|s| !s.data.is_empty()).collect();

        let sampled = Self::sample_series(&non_empty);
        let layout = Self::compute_layout(&sampled, start_ms, end_ms, width, height);
        let analog_paths = Self::build_analog_paths(&sampled, &layout);
        let digital_markup = Self::build_digital_lanes(&sampled, &layout);

        let svg = Self::render_svg(
            width,
            height,
            &layout,
            &sampled,
            &analog_paths,
            &digital_markup,
        );
        (svg, sampled)
    }

    /// Maskiert XML-Sonderzeichen für sichere SVG-Text- und Attributwerte.
    fn escape_xml(input: &str) -> String {
        input
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
    }

    /// Wendet LTTB-Downsampling und Farbzuweisung auf alle nicht-leeren Serien an.
    fn sample_series<'a>(non_empty: &[&'a ChartSeries<'a>]) -> Vec<SampledSeries<'a>> {
        non_empty
            .iter()
            .enumerate()
            .map(|(idx, s)| SampledSeries {
                label: s.label.to_string(),
                style: s.style,
                color: s
                    .color
                    .unwrap_or_else(|| SERIES_PALETTE[idx % SERIES_PALETTE.len()]),
                points: Self::downsample_lttb(s.data, MAX_POINTS_PER_SERIES),
            })
            .collect()
    }

    fn compute_layout(
        sampled: &[SampledSeries<'_>],
        start_ms: i64,
        end_ms: i64,
        width: usize,
        height: usize,
    ) -> ChartLayout {
        let left_pad = 64.0;
        let right_pad = 36.0;
        let top_pad = 44.0;
        let axis_label_space = 34.0;
        let plot_w = ((width as f64) - left_pad - right_pad).max(1.0);
        let base_plot_h = ((height as f64) - top_pad - axis_label_space).max(60.0);

        let digital_count = sampled
            .iter()
            .filter(|s| s.style == ChartStyle::Digital)
            .count();

        let lanes_total_h = if digital_count > 0 {
            (digital_count as f64) * DIGITAL_LANE_HEIGHT
                + ((digital_count.saturating_sub(1)) as f64) * DIGITAL_LANE_GAP
                + 16.0
        } else {
            0.0
        };

        let analog_h = if digital_count > 0 {
            (base_plot_h - lanes_total_h).max(80.0)
        } else {
            base_plot_h
        };

        let digital_top = top_pad + analog_h + 16.0;
        let axis_y = if digital_count > 0 {
            digital_top + lanes_total_h - 4.0
        } else {
            top_pad + analog_h + 18.0
        };
        let svg_height = (axis_y + axis_label_space).max(height as f64);

        let (min_ts, max_ts) = if end_ms > start_ms {
            (start_ms as f64, end_ms as f64)
        } else {
            (0.0, 1.0)
        };
        let (min_val, max_val) = Self::analog_value_bounds(sampled);

        ChartLayout {
            svg_height,
            left_pad,
            top_pad,
            plot_w,
            analog_top: top_pad,
            analog_h,
            digital_top,
            lane_h: DIGITAL_LANE_HEIGHT,
            lane_gap: DIGITAL_LANE_GAP,
            axis_y,
            min_ts,
            max_ts,
            ts_range: (max_ts - min_ts).max(1.0),
            min_val,
            max_val,
            val_range: (max_val - min_val).max(0.0001),
        }
    }

    /// Formatiert einen Unix-Timestamp in Millisekunden als lokale Zeitangabe.
    fn format_timestamp_label(ts_ms: i64, span_ms: i64) -> String {
        let Some(utc_dt) = DateTime::from_timestamp_millis(ts_ms) else {
            return ts_ms.to_string();
        };
        let local_dt = utc_dt.with_timezone(&Local);
        const ONE_DAY_MS: i64 = 24 * 60 * 60 * 1000;

        if span_ms <= ONE_DAY_MS {
            local_dt.format("%H:%M:%S").to_string()
        } else {
            local_dt.format("%d.%m. %H:%M").to_string()
        }
    }
    /// Rendert die gemeinsame Zeitachse mit Tick-Marken, Rasterlinien und Timestamp-Labels.
    fn build_time_axis(layout: &ChartLayout) -> String {
        const TICK_COUNT: usize = 5;
        let mut out = String::new();
        let x_right = layout.left_pad + layout.plot_w;
        let span_ms = (layout.max_ts - layout.min_ts).round() as i64;
        let grid_bottom = if layout.digital_top > layout.analog_top + layout.analog_h {
            layout.axis_y
        } else {
            layout.analog_top + layout.analog_h
        };

        let _ = write!(
            out,
            r##"<line x1="{x_left:.1}" y1="{y_axis:.1}" x2="{x_right:.1}" y2="{y_axis:.1}" stroke="#585b70" stroke-width="1"/>"##,
            x_left = layout.left_pad,
            y_axis = layout.axis_y,
        );

        for i in 0..TICK_COUNT {
            let ratio = i as f64 / (TICK_COUNT - 1) as f64;
            let ts_f64 = layout.min_ts + ratio * (layout.max_ts - layout.min_ts);
            let ts_ms = ts_f64.round() as i64;
            let x = Self::ts_to_x(ts_ms, layout);
            let label = Self::escape_xml(&Self::format_timestamp_label(ts_ms, span_ms));

            let anchor = if i == 0 {
                "start"
            } else if i == TICK_COUNT - 1 {
                "end"
            } else {
                "middle"
            };

            let _ = write!(
                out,
                r##"<line x1="{x:.1}" y1="{y_top:.1}" x2="{x:.1}" y2="{y_grid_bot:.1}" stroke="#313244" stroke-width="1" stroke-dasharray="2,3"/>
                   <line x1="{x:.1}" y1="{y_axis:.1}" x2="{x:.1}" y2="{y_tick_bot:.1}" stroke="#585b70" stroke-width="1"/>
                   <text x="{x:.1}" y="{y_txt:.1}" text-anchor="{anchor}" fill="#a6adc8" font-family="monospace" font-size="10">{label}</text>"##,
                y_top = layout.analog_top,
                y_grid_bot = grid_bottom,
                y_axis = layout.axis_y,
                y_tick_bot = layout.axis_y + 5.0,
                y_txt = layout.axis_y + 18.0,
            );
        }

        out
    }

    /// Ermittelt Minimum und Maximum nur über analoge Serien (`Line` / `Step`),
    /// damit digitale `0`/`1`-Werte die Skala nicht verzerren.
    fn analog_value_bounds(sampled: &[SampledSeries<'_>]) -> (f64, f64) {
        let mut min_val = f64::INFINITY;
        let mut max_val = f64::NEG_INFINITY;

        for s in sampled.iter().filter(|s| s.style != ChartStyle::Digital) {
            let (s_min, s_max) = Self::value_bounds(&s.points);
            min_val = min_val.min(s_min);
            max_val = max_val.max(s_max);
        }

        if !min_val.is_finite() || !max_val.is_finite() {
            (0.0, 1.0)
        } else {
            (min_val, max_val)
        }
    }

    /// Rechnet einen Zeitstempel auf die horizontale SVG-X-Koordinate um.
    fn ts_to_x(ts_ms: i64, layout: &ChartLayout) -> f64 {
        layout.left_pad + ((ts_ms as f64 - layout.min_ts) / layout.ts_range) * layout.plot_w
    }

    /// Rechnet einen analogen Messwert auf die vertikale SVG-Y-Koordinate im oberen Plot um.
    fn val_to_analog_y(val: f64, layout: &ChartLayout) -> f64 {
        layout.analog_top + layout.analog_h
            - ((val - layout.min_val) / layout.val_range) * layout.analog_h
    }

    /// Baut die `<path>`-Elemente für alle analogen Serien (`Line` und `Step`).
    fn build_analog_paths(sampled: &[SampledSeries<'_>], layout: &ChartLayout) -> String {
        let mut out = String::new();

        for s in sampled.iter().filter(|s| s.style != ChartStyle::Digital) {
            let d = Self::build_analog_path(&s.points, layout, s.style);
            let safe_color = Self::escape_xml(s.color);
            let _ = write!(
                out,
                r##"<path d="{d}" fill="none" stroke="{safe_color}" stroke-width="1.5" />"##
            );
        }

        out
    }

    /// Baut den Pfad für eine einzelne analoge Serie (`Line` oder `Step`).
    fn build_analog_path(
        points: &[ApiDataPoint],
        layout: &ChartLayout,
        style: ChartStyle,
    ) -> String {
        let mut path_data = String::with_capacity(points.len() * 20);
        for (i, p) in points.iter().enumerate() {
            let x = Self::ts_to_x(p.ts, layout);
            let y = Self::val_to_analog_y(p.val.as_f64(), layout);
            if i == 0 {
                let _ = write!(path_data, "M {:.1} {:.1}", x, y);
            } else {
                match style {
                    ChartStyle::Line => {
                        let _ = write!(path_data, " L {:.1} {:.1}", x, y);
                    }
                    ChartStyle::Step | ChartStyle::Digital => {
                        let _ = write!(path_data, " H {:.1} V {:.1}", x, y);
                    }
                }
            }
        }
        path_data
    }

    /// Rendert alle `ChartStyle::Digital`-Serien als gestapelte Spuren unter dem analogen Plot.
    fn build_digital_lanes(sampled: &[SampledSeries<'_>], layout: &ChartLayout) -> String {
        let mut out = String::new();
        let digital_series: Vec<&SampledSeries<'_>> = sampled
            .iter()
            .filter(|s| s.style == ChartStyle::Digital)
            .collect();

        for (lane_idx, series) in digital_series.iter().enumerate() {
            let lane_top =
                layout.digital_top + (lane_idx as f64) * (layout.lane_h + layout.lane_gap);
            let y_low = lane_top + layout.lane_h - 4.0;
            let y_high = lane_top + 4.0;
            let y_mid = (y_low + y_high) * 0.5;
            //let safe_label = Self::escape_xml(&series.label);
            let safe_label = "&#11044;"; //Symbol statt Label
            let safe_color = Self::escape_xml(series.color);

            let mut path_data = String::with_capacity(series.points.len() * 20);
            for (i, p) in series.points.iter().enumerate() {
                let x = Self::ts_to_x(p.ts, layout);
                let is_high = p.val.as_f64() != 0.0;
                let y = if is_high { y_high } else { y_low };

                if i == 0 {
                    let _ = write!(path_data, "M {:.1} {:.1}", x, y);
                } else {
                    let _ = write!(path_data, " H {:.1} V {:.1}", x, y);
                }
            }

            let _ = write!(
                out,
                r##"<rect x="{x_left:.1}" y="{lane_top:.1}" width="{plot_w:.1}" height="{lane_h:.1}" fill="#181825" rx="2" />
                   <text x="{label_x:.1}" y="{y_mid:.1}" dominant-baseline="middle" text-anchor="end" fill="{safe_color}" font-family="monospace" font-size="10">{safe_label}</text>
                   <path d="{path_data}" fill="none" stroke="{safe_color}" stroke-width="1.6" />"##,
                x_left = layout.left_pad,
                plot_w = layout.plot_w,
                lane_h = layout.lane_h,
                label_x = layout.left_pad - 8.0,
            );
        }

        out
    }

    /// Baut eine kompakte Legende oben links über dem Plot-Bereich.
    fn build_legend(sampled: &[SampledSeries<'_>], left_pad: f64, top_pad: f64) -> String {
        let mut legend = String::new();
        let mut cursor_x = left_pad;
        let y = (top_pad - 20.0).max(14.0);

        for s in sampled {
            let safe_label = Self::escape_xml(&s.label);
            let safe_color = Self::escape_xml(s.color);
            let _ = write!(
                legend,
                r##"<rect x="{cursor_x:.1}" y="{y_box:.1}" width="12" height="4" fill="{safe_color}" />
                   <text x="{x_txt:.1}" y="{y:.1}" fill="#cdd6f4" font-family="monospace" font-size="11">{safe_label}</text>"##,
                y_box = y - 4.0,
                x_txt = cursor_x + 16.0,
            );
            cursor_x += 24.0 + (s.label.len() as f64) * 7.5;
        }

        legend
    }

    /// Formatiert das fertige SVG-Dokument inklusive Achsen, Legende, Zeitachse und Digital-Spuren.
    #[allow(clippy::too_many_arguments)]
    fn render_svg(
        width: usize,
        _height: usize,
        layout: &ChartLayout,
        sampled: &[SampledSeries<'_>],
        analog_paths: &str,
        digital_markup: &str,
    ) -> String {
        let total_h = layout.svg_height.round() as usize;
        let analog_bottom = layout.analog_top + layout.analog_h;
        let x_right = layout.left_pad + layout.plot_w;
        let y_top_txt = layout.analog_top - 8.0;
        let y_bot_txt = analog_bottom + 12.0;
        let legend = Self::build_legend(sampled, layout.left_pad, layout.top_pad);
        let time_axis = Self::build_time_axis(layout);

        let analog_axes = if sampled.iter().any(|s| s.style != ChartStyle::Digital) {
            let mut axes = format!(
                r##"<line x1="{x_left}" y1="{y_top}" x2="{x_left}" y2="{y_bot}" stroke="#585b70" stroke-width="1"/>
                   <line x1="{x_left}" y1="{y_bot}" x2="{x_right}" y2="{y_bot}" stroke="#585b70" stroke-width="1"/>
                   <text x="{x_right}" y="{y_top_txt}" text-anchor="end" fill="#cdd6f4" font-family="monospace" font-size="11">Max: {max_val:.2}</text>
                   <text x="{x_right}" y="{y_bot_txt}" text-anchor="end" fill="#cdd6f4" font-family="monospace" font-size="11">Min: {min_val:.2}</text>"##,
                x_left = layout.left_pad,
                y_top = layout.analog_top,
                y_bot = analog_bottom,
                min_val = layout.min_val,
                max_val = layout.max_val,
            );

            render_y_axis_grid(
                &mut axes,
                layout.min_val,
                layout.max_val,
                layout.left_pad,
                layout.plot_w,
                layout.analog_top,
                layout.analog_h,
            );

            axes
        } else {
            String::new()
        };

        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {total_h}" width="{width}" height="{total_h}">
                <rect width="100%" height="100%" fill="#1e1e2e" />
                {legend}
                {analog_axes}
                {analog_paths}
                {digital_markup}
                {time_axis}
            </svg>"##
        )
    }
    /// Berechnet Start- und Endindex eines Buckets innerhalb des LTTB-Algorithmus.
    fn bucket_range(bucket_index: usize, bucket_size: f64, len: usize) -> (usize, usize) {
        let start = (bucket_index as f64 * bucket_size).floor() as usize + 1;
        let end = (((bucket_index + 1) as f64 * bucket_size).floor() as usize + 1).min(len);
        (start, end)
    }

    /// Wählt aus einem Bucket den Punkt mit der größten Dreiecksfläche zum Ankerpunkt und Nachbar-Mittelwert.
    #[allow(clippy::too_many_arguments)]
    fn select_best_bucket_point(
        data: &[ApiDataPoint],
        bucket_start: usize,
        bucket_end: usize,
        anchor_x: f64,
        anchor_y: f64,
        avg_x: f64,
        avg_y: f64,
    ) -> usize {
        let mut max_area = -1.0_f64;
        let mut best_idx = bucket_start;

        for idx in bucket_start..bucket_end {
            let area = Self::triangle_area(
                anchor_x,
                anchor_y,
                data[idx].ts as f64,
                data[idx].val.as_f64(),
                avg_x,
                avg_y,
            );
            if area > max_area {
                max_area = area;
                best_idx = idx;
            }
        }

        best_idx
    }

    /// Reduziert Datenpunkte mit Largest-Triangle-Three-Buckets (LTTB) auf `threshold` Punkte.
    pub fn downsample_lttb(data: &[ApiDataPoint], threshold: usize) -> Vec<ApiDataPoint> {
        let len = data.len();
        if threshold >= len || threshold < 3 {
            return data.to_vec();
        }

        let mut sampled = Vec::with_capacity(threshold);
        sampled.push(data[0].clone());

        let bucket_size = (len - 2) as f64 / (threshold - 2) as f64;
        let mut a_idx: usize = 0;

        for i in 0..(threshold - 2) {
            let (next_start, next_end) = Self::bucket_range(i + 1, bucket_size, len);
            let (avg_x, avg_y) = Self::bucket_average(data, next_start, next_end);

            let (bucket_start, bucket_end) = Self::bucket_range(i, bucket_size, len);
            let anchor_x = data[a_idx].ts as f64;
            let anchor_y = data[a_idx].val.as_f64();

            let best_idx = Self::select_best_bucket_point(
                data,
                bucket_start,
                bucket_end,
                anchor_x,
                anchor_y,
                avg_x,
                avg_y,
            );

            sampled.push(data[best_idx].clone());
            a_idx = best_idx;
        }

        sampled.push(data[len - 1].clone());
        sampled
    }

    /// Berechnet den Mittelwert aus Zeitstempel (`x`) und Wert (`y`) eines Slice-Bereichs.
    fn bucket_average(data: &[ApiDataPoint], start: usize, end: usize) -> (f64, f64) {
        if start >= end || end > data.len() {
            let last = data.last().unwrap();
            return (last.ts as f64, last.val.as_f64());
        }

        let count = (end - start) as f64;
        let mut sum_x = 0.0;
        let mut sum_y = 0.0;
        for p in &data[start..end] {
            sum_x += p.ts as f64;
            sum_y += p.val.as_f64();
        }
        (sum_x / count, sum_y / count)
    }

    /// Berechnet die doppelte Fläche eines Dreiecks aus drei `(x, y)`-Punkten.
    fn triangle_area(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64) -> f64 {
        ((ax - cx) * (by - ay) - (ax - bx) * (cy - ay)).abs()
    }

    /// Ermittelt Minimum und Maximum aller Messwerte in `points`.
    fn value_bounds(points: &[ApiDataPoint]) -> (f64, f64) {
        let mut min_val = f64::INFINITY;
        let mut max_val = f64::NEG_INFINITY;
        for p in points {
            let v = p.val.as_f64();
            if v < min_val {
                min_val = v;
            }
            if v > max_val {
                max_val = v;
            }
        }
        (min_val, max_val)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::TypedValue;

    #[test]
    fn sampled_chart_data_uses_the_rendered_point_limit() {
        let data: Vec<ApiDataPoint> = (0..10_000)
            .map(|ts| ApiDataPoint {
                ts,
                val: TypedValue::Real((ts % 100) as f64),
            })
            .collect();
        let series = [ChartSeries {
            label: "Test",
            data: &data,
            style: ChartStyle::Line,
            color: None,
        }];

        let (svg, sampled) =
            SvgChartGenerator::generate_multi_chart_with_sampled_data(&series, 0, 5_000, 1200, 400);

        assert!(svg.starts_with("<svg"));
        assert_eq!(sampled.len(), 1);
        assert_eq!(sampled[0].len(), MAX_POINTS_PER_SERIES);
        assert_eq!(sampled[0].first().unwrap().ts, data[0].ts);
        assert_eq!(sampled[0].last().unwrap().ts, data[data.len() - 1].ts);
    }
}
