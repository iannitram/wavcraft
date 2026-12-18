//! Interactive frequency-response graph, coordinate transforms, and vertical Master Gain fader.

use egui::{Align2, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use wavcraft_core::effects::{parametric_eq_response_db, peq};

use super::{GRAPH_BANDS, GRAPH_H, MAX_HZ, MIN_HZ, PeqUiState, band_mask};
use crate::theme;

const GRAPH_W: f32 = 576.0;
const GAIN_W: f32 = 58.0;
const DB_AXIS_W: f32 = 34.0;
const FREQ_AXIS_H: f32 = 22.0;

/// Maps a frequency in Hz (clamped to 20–20,000 Hz) to an x pixel coordinate on the logarithmic plot axis.
fn hz_to_x(hz: f64, plot: Rect) -> f32 {
    let f = hz.clamp(MIN_HZ, MAX_HZ);
    let t = (f / MIN_HZ).ln() / (MAX_HZ / MIN_HZ).ln();
    plot.left() + t as f32 * plot.width()
}

/// Inverse of `hz_to_x`: maps a plot x pixel coordinate back to a frequency in Hz on the 20–20,000 Hz log scale.
fn x_to_hz(x: f32, plot: Rect) -> f64 {
    let t = f64::from(((x - plot.left()) / plot.width().max(1.0)).clamp(0.0, 1.0));
    (MIN_HZ * (MAX_HZ / MIN_HZ).powf(t)).clamp(MIN_HZ, MAX_HZ)
}

/// Maps a gain value in dB (clamped to `-max_db..=max_db`) to a y pixel coordinate, with positive dB toward the top.
fn db_to_y(db: f64, max_db: f64, plot: Rect) -> f32 {
    let t = ((max_db - db.clamp(-max_db, max_db)) / (2.0 * max_db)).clamp(0.0, 1.0);
    plot.top() + t as f32 * plot.height()
}

/// Inverse of `db_to_y`: maps a plot y pixel coordinate back to gain in dB, clamped to the -48..+48 dB range.
fn y_to_db(y: f32, max_db: f64, plot: Rect) -> f64 {
    let t = f64::from(((y - plot.top()) / plot.height().max(1.0)).clamp(0.0, 1.0));
    (max_db - t * 2.0 * max_db).clamp(-48.0, 48.0)
}

/// Vertical Gain slider (-80..+40 dB) with calibrated ticks and accent readout.
pub(super) fn draw_gain_fader(ui: &mut Ui, gain_db: &mut f64) {
    let pal = theme::pal();
    ui.vertical(|ui| {
        ui.set_width(GAIN_W);
        ui.horizontal(|ui| {
            ui.add_space(theme::metrics().space_14);
            ui.label(egui::RichText::new("Gain").color(pal.text_dim));
        });
        let (rect, resp) = ui.allocate_exact_size(vec2(GAIN_W, GRAPH_H - theme::metrics().eq_gain_slider_inset), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        let track_x = rect.right() - 16.0;
        let top_y = rect.top() + 10.0;
        let bot_y = rect.bottom() - 10.0;
        let span_y = (bot_y - top_y).max(1.0);
        // Linear map across the 120 dB fader span (+40 dB at top_y down to -80 dB at bot_y).
        let y_of = |db: f64| top_y + ((40.0 - db.clamp(-80.0, 40.0)) / 120.0) as f32 * span_y;

        p.line_segment([pos2(track_x, top_y), pos2(track_x, bot_y)], Stroke::new(2.0, pal.divider));
        for tick in [40, 20, 0, -20, -40, -60, -80] {
            let y = y_of(f64::from(tick));
            p.line_segment([pos2(track_x - 5.0, y), pos2(track_x + 5.0, y)], Stroke::new(1.0, pal.divider));
            p.text(pos2(track_x - 8.0, y), Align2::RIGHT_CENTER, format!("{tick}"), FontId::monospace(theme::metrics().text_9_5), pal.text_dim);
        }
        if (resp.clicked() || resp.dragged())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let frac = f64::from(((pos.y - top_y) / span_y).clamp(0.0, 1.0));
            *gain_db = (40.0 - frac * 120.0).clamp(-80.0, 40.0);
        }
        if resp.double_clicked() {
            *gain_db = 0.0;
        }
        let thumb_y = y_of(*gain_db);
        p.circle_filled(pos2(track_x, thumb_y), 6.0, pal.well);
        p.circle_stroke(pos2(track_x, thumb_y), 6.0, Stroke::new(2.0, if resp.hovered() || resp.dragged() { pal.accent } else { pal.text }));

        ui.add_space(theme::metrics().space_xs);
        ui.horizontal(|ui| {
            ui.add_space(theme::metrics().space_s);
            let dv = ui.add(egui::DragValue::new(gain_db).speed(0.2).range(-80.0..=40.0).fixed_decimals(1).suffix(" dB"));
            if dv.double_clicked() {
                *gain_db = 0.0;
            }
        });
    });
}

/// Interactive frequency-response graph with log-frequency grid, exact biquad curve, and draggable nodes.
pub(super) fn draw_response_graph(ui: &mut Ui, values: &mut [f64], state: &mut PeqUiState, max_db: f64) {
    let pal = theme::pal();
    let total_size = vec2(GRAPH_W + DB_AXIS_W, GRAPH_H + FREQ_AXIS_H);
    let (outer, resp) = ui.allocate_exact_size(total_size, Sense::click_and_drag());
    let plot = Rect::from_min_size(outer.min, vec2(GRAPH_W, GRAPH_H));
    let p = ui.painter_at(outer);

    // Pure dark canvas + border.
    p.rect_filled(plot, 0.0, pal.background);
    p.rect_stroke(plot, 0.0, Stroke::new(1.0, pal.divider), StrokeKind::Inside);

    // Horizontal dB gridlines and right-hand dB ruler labels.
    let db_ticks: &[f64] = if max_db > 20.0 { &[48.0, 32.0, 16.0, 0.0, -16.0, -32.0, -48.0] } else { &[15.0, 10.0, 5.0, 0.0, -5.0, -10.0, -15.0] };
    let minor_step = if max_db > 20.0 { 8.0 } else { 2.5 };
    let mut g = -max_db;
    while g <= max_db + 0.01 {
        let y = db_to_y(g, max_db, plot);
        let major = db_ticks.iter().any(|t| (*t - g).abs() < 0.01);
        let col = if g.abs() < 0.01 {
            pal.divider
        } else if major {
            pal.hairline
        } else {
            theme::with_alpha(pal.hairline, 90)
        };
        p.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, col));
        g += minor_step;
    }
    p.text(pos2(plot.right() + 14.0, plot.top() + 2.0), Align2::CENTER_TOP, "dB", FontId::proportional(theme::metrics().text_9_5), pal.text_dim);
    for &t in db_ticks {
        let y = db_to_y(t, max_db, plot);
        p.line_segment([pos2(plot.right(), y), pos2(plot.right() + 4.0, y)], Stroke::new(1.0, pal.divider));
        p.text(pos2(plot.right() + 7.0, y), Align2::LEFT_CENTER, format!("{t:.0}"), FontId::monospace(theme::metrics().text_9_5), pal.text_dim);
    }

    // Vertical log-frequency gridlines and bottom Hz axis labels.
    let freq_lines: &[(f64, Option<&str>)] = &[
        (20.0, Some("Hz")),
        (30.0, Some("30")),
        (40.0, Some("40")),
        (50.0, Some("50")),
        (60.0, Some("60")),
        (70.0, Some("70")),
        (80.0, Some("80")),
        (90.0, None),
        (100.0, Some("100")),
        (200.0, Some("200")),
        (300.0, Some("300")),
        (400.0, Some("400")),
        (500.0, Some("500")),
        (600.0, None),
        (700.0, Some("700")),
        (800.0, None),
        (900.0, None),
        (1000.0, Some("1k")),
        (2000.0, Some("2k")),
        (3000.0, Some("3k")),
        (4000.0, Some("4k")),
        (5000.0, Some("5k")),
        (6000.0, Some("6k")),
        (7000.0, Some("7k")),
        (8000.0, Some("8k")),
        (9000.0, None),
        (10000.0, Some("10k")),
        (20000.0, Some("20k")),
    ];
    for &(hz, label) in freq_lines {
        let x = hz_to_x(hz, plot);
        let decade = matches!(hz as u32, 100 | 1000 | 10000);
        let col = if decade { pal.divider } else { pal.hairline };
        p.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], Stroke::new(1.0, col));
        if let Some(txt) = label {
            p.line_segment([pos2(x, plot.bottom()), pos2(x, plot.bottom() + 4.0)], Stroke::new(1.0, pal.divider));
            let text_col = if decade { pal.text } else { pal.text_dim };
            p.text(pos2(x, plot.bottom() + 6.0), Align2::CENTER_TOP, txt, FontId::monospace(theme::metrics().text_9), text_col);
        }
    }

    // Combined frequency-response curve (exact biquad transfer function).
    let plot_p = ui.painter_at(plot);
    let power_on = values[peq::POWER] >= 0.5;
    let curve_col = if power_on { pal.accent } else { pal.text_faint };
    let samples = 240usize;
    let mut curve_pts = Vec::with_capacity(samples + 1);
    let zero_y = db_to_y(0.0, max_db, plot);
    for i in 0..=samples {
        let t = i as f64 / samples as f64;
        let hz = MIN_HZ * (MAX_HZ / MIN_HZ).powf(t);
        let db = parametric_eq_response_db(values, hz, 48_000.0);
        let x = plot.left() + t as f32 * plot.width();
        let y = db_to_y(db, max_db, plot);
        curve_pts.push(pos2(x, y));
    }
    // Subtle translucent area fill between 0 dB and the curve.
    if power_on {
        let fill_col = theme::with_alpha(pal.accent, 36);
        for w in curve_pts.windows(2) {
            let quad = vec![pos2(w[0].x, zero_y), w[0], w[1], pos2(w[1].x, zero_y)];
            plot_p.add(Shape::convex_polygon(quad, fill_col, Stroke::NONE));
        }
    }
    plot_p.add(Shape::line(curve_pts, Stroke::new(2.0, curve_col)));

    // Compute screen positions of all draggable nodes (0..7 = L, 1..5, H; 7 = HP; 8 = LP).
    let mask = band_mask(values);
    let mut node_pos: Vec<(usize, Pos2, &'static str, bool)> = Vec::with_capacity(9);
    for (idx, b) in GRAPH_BANDS.iter().enumerate() {
        let on = (mask & b.mask_bit) != 0;
        let x = hz_to_x(values[b.freq_idx], plot);
        let y = db_to_y(values[b.gain_idx], max_db, plot);
        node_pos.push((idx, pos2(x, y), b.label, on));
    }
    if values[peq::HP_ON] >= 0.5 {
        let x = hz_to_x(values[peq::HP_FREQ], plot);
        let y = db_to_y(-3.0, max_db, plot);
        node_pos.push((7, pos2(x, y), "HP", true));
    }
    if values[peq::LP_ON] >= 0.5 {
        let x = hz_to_x(values[peq::LP_FREQ], plot);
        let y = db_to_y(-3.0, max_db, plot);
        node_pos.push((8, pos2(x, y), "LP", true));
    }

    // Handle node picking, dragging, wheel-Q, and double-click flatten.
    let hit_radius = 12.0_f32;
    let nearest = |pt: Pos2| -> Option<usize> {
        node_pos
            .iter()
            .filter(|(_, _, _, on)| *on)
            .filter_map(|&(idx, pos, _, _)| {
                let d = pos.distance(pt);
                (d <= hit_radius).then_some((idx, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(idx, _)| idx)
    };

    if resp.drag_started()
        && let Some(pt) = ui.input(|i| i.pointer.press_origin()).or_else(|| resp.interact_pointer_pos())
    {
        state.dragging_node = nearest(pt);
    }
    if resp.dragged()
        && let (Some(idx), Some(pt)) = (state.dragging_node, resp.interact_pointer_pos())
    {
        let hz = x_to_hz(pt.x, plot);
        let db = y_to_db(pt.y, max_db, plot);
        match idx {
            0..=6 => {
                let b = &GRAPH_BANDS[idx];
                values[b.freq_idx] = hz.round().clamp(MIN_HZ, MAX_HZ);
                values[b.gain_idx] = (db * 10.0).round() / 10.0;
            }
            7 => values[peq::HP_FREQ] = hz.round().clamp(MIN_HZ, MAX_HZ),
            8 => values[peq::LP_FREQ] = hz.round().clamp(MIN_HZ, MAX_HZ),
            _ => {}
        }
    }
    if resp.drag_stopped() {
        state.dragging_node = None;
    }
    if resp.double_clicked()
        && let Some(pt) = resp.interact_pointer_pos()
        && let Some(idx) = nearest(pt)
        && idx < GRAPH_BANDS.len()
    {
        values[GRAPH_BANDS[idx].gain_idx] = 0.0;
    }
    // Mouse wheel over a peaking bell node adjusts Q smoothly.
    if let Some(hover_pt) = ui.input(|i| i.pointer.hover_pos())
        && plot.contains(hover_pt)
    {
        let wheel_y = ui.input(|i| i.smooth_scroll_delta.y);
        if wheel_y.abs() > 0.1
            && let Some(idx) = state.dragging_node.or_else(|| nearest(hover_pt))
            && let Some(b) = GRAPH_BANDS.get(idx)
            && let Some(qi) = b.q_idx
        {
            // Multiplicative step (~12% per scroll notch) gives uniform perceived Q bandwidth changes across 0.1..100.
            let factor = if wheel_y > 0.0 { 1.12 } else { 1.0 / 1.12 };
            values[qi] = (values[qi] * factor).clamp(0.1, 100.0);
        }
    }

    // Draw nodes and labels.
    let hovered = ui.input(|i| i.pointer.hover_pos()).and_then(nearest);
    for (idx, pos, label, on) in node_pos {
        if !on {
            continue;
        }
        let active = state.dragging_node == Some(idx) || hovered == Some(idx);
        let sz = if active { 9.0 } else { 7.0 };
        let sq = Rect::from_center_size(pos, vec2(sz, sz));
        if active {
            plot_p.rect_filled(sq.expand(2.5), 2.0, theme::with_alpha(pal.accent, 110));
        }
        plot_p.rect_filled(sq, 1.0, pal.white);
        plot_p.rect_stroke(sq, 1.0, Stroke::new(1.0, if active { pal.accent } else { pal.black }), StrokeKind::Outside);
        let label_y = (pos.y - 12.0).max(plot.top() + 8.0);
        plot_p.text(
            pos2(pos.x, label_y),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(theme::metrics().text_10_5),
            if active { pal.accent } else { pal.white },
        );
    }
}
