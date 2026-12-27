//! Interactive frequency-response graph container, draggable band nodes, and wheel-Q control.

use egui::{Align2, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use wavcraft_core::effects::peq;

use super::coords::{db_to_y, hz_to_x, x_to_hz, y_to_db};
use super::grid::{draw_grid_and_axes, draw_response_curve};
use super::{DB_AXIS_W, FREQ_AXIS_H, GRAPH_W};
use crate::parametric_eq_ui::{GRAPH_BANDS, GRAPH_H, MAX_HZ, MIN_HZ, PeqUiState, band_mask};
use crate::theme;

/// Interactive frequency-response graph with log-frequency grid, exact biquad curve, and draggable nodes.
pub(in crate::parametric_eq_ui) fn draw_response_graph(ui: &mut Ui, values: &mut [f64], state: &mut PeqUiState, max_db: f64) {
    let total_size = vec2(GRAPH_W + DB_AXIS_W, GRAPH_H + FREQ_AXIS_H);
    let (outer, resp) = ui.allocate_exact_size(total_size, Sense::click_and_drag());
    let plot = Rect::from_min_size(outer.min, vec2(GRAPH_W, GRAPH_H));
    let p = ui.painter_at(outer);

    draw_grid_and_axes(&p, plot, max_db);
    let plot_p = ui.painter_at(plot);
    draw_response_curve(&plot_p, plot, values, max_db);

    let node_pos = collect_nodes(values, plot, max_db);
    handle_node_interactions(ui, &resp, plot, values, state, max_db, &node_pos);
    draw_nodes(&plot_p, ui, plot, state, &node_pos);
}

/// Compute screen positions of all draggable EQ nodes (0..7 = L, 1..5, H; 7 = HP; 8 = LP).
fn collect_nodes(values: &[f64], plot: Rect, max_db: f64) -> Vec<(usize, Pos2, &'static str, bool)> {
    let mask = band_mask(values);
    let mut node_pos = Vec::with_capacity(9);
    for (idx, b) in GRAPH_BANDS.iter().enumerate() {
        let on = (mask & b.mask_bit) != 0;
        let x = hz_to_x(values[b.freq_idx], plot);
        let y = db_to_y(values[b.gain_idx], max_db, plot);
        node_pos.push((idx, pos2(x, y), b.label, on));
    }
    if values[peq::HP_ON] >= 0.5 {
        node_pos.push((7, pos2(hz_to_x(values[peq::HP_FREQ], plot), db_to_y(-3.0, max_db, plot)), "HP", true));
    }
    if values[peq::LP_ON] >= 0.5 {
        node_pos.push((8, pos2(hz_to_x(values[peq::LP_FREQ], plot), db_to_y(-3.0, max_db, plot)), "LP", true));
    }
    node_pos
}

/// Return the nearest active node index within `hit_radius` pixels of `pt`.
fn nearest_node(node_pos: &[(usize, Pos2, &'static str, bool)], pt: Pos2) -> Option<usize> {
    let hit_radius = 12.0_f32;
    node_pos
        .iter()
        .filter(|(_, _, _, on)| *on)
        .filter_map(|&(idx, pos, _, _)| {
            let d = pos.distance(pt);
            (d <= hit_radius).then_some((idx, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(idx, _)| idx)
}

/// Handle node picking, dragging, double-click gain reset, and mouse-wheel Q adjustments.
fn handle_node_interactions(
    ui: &Ui,
    resp: &Response,
    plot: Rect,
    values: &mut [f64],
    state: &mut PeqUiState,
    max_db: f64,
    node_pos: &[(usize, Pos2, &'static str, bool)],
) {
    if resp.drag_started()
        && let Some(pt) = ui.input(|i| i.pointer.press_origin()).or_else(|| resp.interact_pointer_pos())
    {
        state.dragging_node = nearest_node(node_pos, pt);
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
        && let Some(idx) = nearest_node(node_pos, pt)
        && idx < GRAPH_BANDS.len()
    {
        values[GRAPH_BANDS[idx].gain_idx] = 0.0;
    }
    if let Some(hover_pt) = ui.input(|i| i.pointer.hover_pos())
        && plot.contains(hover_pt)
    {
        let wheel_y = ui.input(|i| i.smooth_scroll_delta.y);
        if wheel_y.abs() > 0.1
            && let Some(idx) = state.dragging_node.or_else(|| nearest_node(node_pos, hover_pt))
            && let Some(b) = GRAPH_BANDS.get(idx)
            && let Some(qi) = b.q_idx
        {
            // Multiplicative step (~12% per scroll notch) gives uniform perceived Q bandwidth changes across 0.05..10000.
            let factor = if wheel_y > 0.0 { 1.12 } else { 1.0 / 1.12 };
            values[qi] = (values[qi] * factor).clamp(0.05, 10_000.0);
        }
    }
}

/// Paint all enabled node handles and their labels over the graph plot.
fn draw_nodes(plot_p: &Painter, ui: &Ui, plot: Rect, state: &PeqUiState, node_pos: &[(usize, Pos2, &'static str, bool)]) {
    let pal = theme::pal();
    let hovered = ui.input(|i| i.pointer.hover_pos()).and_then(|pt| nearest_node(node_pos, pt));
    for &(idx, pos, label, on) in node_pos {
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
            if active { pal.accent } else { pal.canvas_text },
        );
    }
}
