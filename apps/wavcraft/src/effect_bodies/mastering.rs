//! Bespoke Audition-style dialog body for the Mastering effect.

use egui::{Align2, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};
use wavcraft_core::effects::mastering;

use super::widgets::toggle;
use crate::effect_frame::{SLIDER_W, freq_grid, group, hz_x, row_label, tick_slider, tick_text, value_field, x_hz};
use crate::theme;

const GRAPH_TOP_DB: f64 = 15.0;
const GRAPH_BOTTOM_DB: f64 = -30.0;
const GRAPH_STEP_DB: f64 = 5.0;
const EQ_GRAPH_W: f32 = 340.0;
const EQ_GRAPH_H: f32 = 220.0;

const BANDS: [(&str, usize, usize, usize, usize); 3] = [
    ("Low Shelf Enable", mastering::LOW_ON, mastering::LOW_FREQ_HZ, mastering::LOW_GAIN_DB, mastering::LOW_Q),
    ("Peaking Enable", mastering::PEAK_ON, mastering::PEAK_FREQ_HZ, mastering::PEAK_GAIN_DB, mastering::PEAK_Q),
    ("High Shelf Enable", mastering::HIGH_ON, mastering::HIGH_FREQ_HZ, mastering::HIGH_GAIN_DB, mastering::HIGH_Q),
];

/// Draw the interactive 3-band EQ graph (`20 Hz..20 kHz`, `-30..+15 dB`) with draggable handles
/// for every enabled band.
fn eq_graph(ui: &mut Ui, v: &mut [f64]) {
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

/// Mastering dialog body: Equalizer (graph + 3 switchable bands) on the left; Reverb, Exciter,
/// Widener, Loudness Maximizer and Output Gain stacked on the right.
pub(super) fn mastering(ui: &mut Ui, v: &mut [f64]) {
    let m = theme::metrics();
    let right_label_w = m.text_field_tiny_width;
    ui.horizontal_top(|ui| {
        group(ui, "Equalizer", |ui| {
            eq_graph(ui, v);
            ui.add_space(m.space_6);
            for &(label, on, fi, gi, qi) in &BANDS {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(m.text_field_name_width, ui.spacing().interact_size.y),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            toggle(ui, &mut v[on], label);
                        },
                    );
                    value_field(ui, &mut v[fi], 20.0..=20_000.0, "Hz", 1);
                    value_field(ui, &mut v[gi], -30.0..=15.0, "dB", 1);
                    value_field(ui, &mut v[qi], 0.2..=12.0, "Q", 1);
                });
            }
        });

        ui.add_space(m.space_s);

        ui.vertical(|ui| {
            group(ui, "Reverb", |ui| {
                ui.horizontal(|ui| {
                    row_label(ui, "Amount:", right_label_w);
                    tick_slider(ui, &mut v[mastering::REVERB], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], SLIDER_W, false);
                    value_field(ui, &mut v[mastering::REVERB], 0.0..=100.0, "%", 0);
                });
            });
            ui.add_space(m.space_6);

            group(ui, "Exciter", |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(right_label_w);
                    for (idx, name) in mastering::EXCITER_MODES.iter().enumerate() {
                        ui.radio_value(&mut v[mastering::EXCITER_MODE], idx as f64, *name);
                    }
                });
                ui.horizontal(|ui| {
                    row_label(ui, "Amount:", right_label_w);
                    tick_slider(ui, &mut v[mastering::EXCITER], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], SLIDER_W, false);
                    value_field(ui, &mut v[mastering::EXCITER], 0.0..=100.0, "%", 0);
                });
            });
            ui.add_space(m.space_6);

            group(ui, "Widener", |ui| {
                ui.horizontal(|ui| {
                    row_label(ui, "Amount:", right_label_w);
                    tick_slider(ui, &mut v[mastering::WIDENER], -100.0..=100.0, &[-100.0, -50.0, 0.0, 50.0, 100.0], SLIDER_W, false);
                    value_field(ui, &mut v[mastering::WIDENER], -100.0..=100.0, "%", 0);
                });
            });
            ui.add_space(m.space_6);

            group(ui, "Loudness Maximizer", |ui| {
                ui.horizontal(|ui| {
                    row_label(ui, "Amount:", right_label_w);
                    tick_slider(ui, &mut v[mastering::MAXIMIZER], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], SLIDER_W, false);
                    value_field(ui, &mut v[mastering::MAXIMIZER], 0.0..=100.0, "%", 0);
                });
            });
            ui.add_space(m.space_6);

            group(ui, "Output Gain", |ui| {
                ui.horizontal(|ui| {
                    row_label(ui, "Amount:", right_label_w);
                    tick_slider(ui, &mut v[mastering::OUTPUT_GAIN_DB], -30.0..=15.0, &[-30.0, -20.0, -10.0, 0.0, 10.0], SLIDER_W, false);
                    value_field(ui, &mut v[mastering::OUTPUT_GAIN_DB], -30.0..=15.0, "dB", 1);
                });
            });
        });
    });
}
