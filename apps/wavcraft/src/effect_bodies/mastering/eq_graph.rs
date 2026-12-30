//! Interactive 3-band EQ response graph for the Mastering dialog body.

use egui::{Align2, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};
use wavcraft_core::effects::mastering;

use super::BANDS;
use crate::effect_frame::{freq_grid, hz_x, tick_text, x_hz};
use crate::theme;

/// Top dB bound of the Mastering EQ graph.
const GRAPH_TOP_DB: f64 = 15.0;
/// Bottom dB bound of the Mastering EQ graph.
const GRAPH_BOTTOM_DB: f64 = -30.0;
/// Grid line dB step of the Mastering EQ graph.
const GRAPH_STEP_DB: f64 = 5.0;
/// Width of the Mastering EQ graph in logical pixels.
const EQ_GRAPH_W: f32 = 340.0;
/// Height of the Mastering EQ graph in logical pixels.
const EQ_GRAPH_H: f32 = 220.0;

/// Draw the interactive 3-band EQ graph (`20 Hz..20 kHz`, `-30..+15 dB`) with draggable handles
/// for every enabled band.
pub(super) fn eq_graph(ui: &mut Ui, v: &mut [f64]) {
    let pal = theme::pal();
    let m = theme::metrics();
    let (rect, resp) = ui.allocate_exact_size(vec2(EQ_GRAPH_W, EQ_GRAPH_H), Sense::click_and_drag());
    let plot = Rect::from_min_max(rect.min + vec2(m.space_s, m.space_s), rect.max - vec2(m.nav_height, m.control_height));
    let painter = ui.painter_at(rect);
    painter.rect_filled(plot, 0.0, pal.background);
    freq_grid(&painter, plot);

    let y_at = |db: f64| plot.top() + plot.height() * ((GRAPH_TOP_DB - db) / (GRAPH_TOP_DB - GRAPH_BOTTOM_DB)).clamp(0.0, 1.0) as f32;
    let db_at_y = |y: f32| {
        let frac = f64::from(((y - plot.top()) / plot.height().max(1.0)).clamp(0.0, 1.0));
        (GRAPH_TOP_DB - frac * (GRAPH_TOP_DB - GRAPH_BOTTOM_DB)).clamp(GRAPH_BOTTOM_DB, GRAPH_TOP_DB)
    };

    let mut db = GRAPH_TOP_DB;
    while db >= GRAPH_BOTTOM_DB - 1e-9 {
        let y = y_at(db);
        painter.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, pal.grid));
        painter.text(pos2(plot.right() + 4.0, y), Align2::LEFT_CENTER, tick_text(db), FontId::proportional(m.text_9), pal.text_dim);
        db -= GRAPH_STEP_DB;
    }

    let drag_id = resp.id.with("mastering_drag_band");
    let mut active_drag: Option<usize> = ui.ctx().memory(|mem| mem.data.get_temp(drag_id));
    if resp.drag_started()
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let mut best: Option<(usize, f32)> = None;
        for (idx, &(_, on, fi, gi, _)) in BANDS.iter().enumerate() {
            if v[on] < 0.5 {
                continue;
            }
            let p = pos2(hz_x(v[fi], plot), y_at(v[gi]));
            let dist = p.distance(pos);
            if dist <= m.handle_grab * 2.0 && best.is_none_or(|(_, d)| dist < d) {
                best = Some((idx, dist));
            }
        }
        active_drag = best.map(|(i, _)| i);
        ui.ctx().memory_mut(|mem| mem.data.insert_temp(drag_id, active_drag));
    }
    if resp.dragged()
        && let (Some(idx), Some(pos)) = (active_drag, resp.interact_pointer_pos())
    {
        let (_, _, fi, gi, _) = BANDS[idx];
        v[fi] = x_hz(pos.x, plot).clamp(20.0, 20_000.0);
        v[gi] = (db_at_y(pos.y) * 10.0).round() / 10.0;
    }
    if resp.drag_stopped() {
        ui.ctx().memory_mut(|mem| mem.data.remove_temp::<Option<usize>>(drag_id));
    }

    let shown = v.to_vec();
    let points: Vec<_> = (0..=plot.width() as usize)
        .map(|k| {
            let x = plot.left() + k as f32;
            pos2(x, y_at(mastering::response_db(&shown, x_hz(x, plot), 48_000.0)))
        })
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(1.5, pal.alert)));

    let node_side = m.space_6 + m.line_width;
    for &(_, on, fi, gi, _) in &BANDS {
        if v[on] < 0.5 {
            continue;
        }
        let c = pos2(hz_x(v[fi], plot), y_at(v[gi]));
        let box_rect = Rect::from_center_size(c, vec2(node_side, node_side));
        painter.rect_filled(box_rect, 0.0, pal.white);
        painter.rect_stroke(box_rect, 0.0, Stroke::new(m.line_width, pal.text_strong), egui::StrokeKind::Outside);
    }
}
