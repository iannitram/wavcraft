//! Bespoke Audition-style dialog body for DeHummer (`Effects > Noise Reduction / Restoration > DeHummer`).

use egui::{Align2, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};
use wavcraft_core::effects::dehummer;

use super::widgets::{count_menu, toggle};
use super::{CHECK_INDENT, GRAPH_H, LABEL_W};
use crate::effect_frame::{freq_grid, hz_x, row_label, slider_row, tick_text, value_field, wide_group, x_hz};
use crate::theme;

const GRAPH_TOP_DB: f64 = 5.0;
const GRAPH_BOTTOM_DB: f64 = -80.0;

/// Draw the interactive DeHummer response graph (`20 Hz..20 kHz`, `-80..+5 dB`) with a draggable
/// handle for the Base Filter `(Frequency, Gain)`.
fn dehummer_graph(ui: &mut Ui, v: &mut [f64]) {
    let pal = theme::pal();
    let m = theme::metrics();
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(m.about_dialog_height), GRAPH_H), Sense::click_and_drag());
    let plot = Rect::from_min_max(rect.min + vec2(m.space_s, m.space_s), rect.max - vec2(m.nav_height, m.control_height));
    let painter = ui.painter_at(rect);
    painter.rect_filled(plot, 0.0, pal.background);
    freq_grid(&painter, plot);

    let y_at = |db: f64| plot.top() + plot.height() * ((GRAPH_TOP_DB - db) / (GRAPH_TOP_DB - GRAPH_BOTTOM_DB)).clamp(0.0, 1.0) as f32;
    let db_at_y = |y: f32| {
        let frac = f64::from(((y - plot.top()) / plot.height().max(1.0)).clamp(0.0, 1.0));
        (GRAPH_TOP_DB - frac * (GRAPH_TOP_DB - GRAPH_BOTTOM_DB)).clamp(GRAPH_BOTTOM_DB, GRAPH_TOP_DB)
    };

    for tick in [0.0, -10.0, -20.0, -30.0, -40.0, -50.0, -60.0, -70.0, -80.0] {
        let y = y_at(tick);
        painter.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, pal.grid));
        painter.text(pos2(plot.right() + m.space_xs, y), Align2::LEFT_CENTER, tick_text(tick), FontId::proportional(m.text_9), pal.text_dim);
    }

    if (resp.dragged() || resp.clicked())
        && let Some(pos) = resp.interact_pointer_pos()
        && plot.expand(m.handle_grab).contains(pos)
    {
        v[dehummer::FREQUENCY] = x_hz(pos.x, plot).clamp(20.0, 20_000.0).round();
        v[dehummer::GAIN_DB] = (db_at_y(pos.y) * 10.0).round() / 10.0;
    }

    let shown = v.to_vec();
    let points: Vec<_> = (0..=plot.width() as usize)
        .map(|k| {
            let x = plot.left() + k as f32;
            pos2(x, y_at(dehummer::response_db(&shown, x_hz(x, plot), 48_000.0)))
        })
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(1.5, pal.alert)));

    let node_side = m.space_6 + m.line_width;
    let handle = pos2(hz_x(v[dehummer::FREQUENCY], plot), y_at(v[dehummer::GAIN_DB]));
    let handle_rect = Rect::from_center_size(handle, vec2(node_side, node_side));
    painter.rect_filled(handle_rect, 0.0, pal.white);
    painter.rect_stroke(handle_rect, 0.0, Stroke::new(m.line_width, pal.text_strong), egui::StrokeKind::Outside);
}

/// DeHummer dialog body: response graph, Base Filter box (Frequency, Q, Gain), Number of
/// Harmonics dropdown, Harmonic Slope slider, and Output Hum Only toggle.
pub(super) fn dehummer(ui: &mut Ui, v: &mut [f64]) {
    let m = theme::metrics();
    dehummer_graph(ui, v);
    ui.add_space(m.space_6);

    wide_group(ui, "Base Filter", |ui| {
        ui.horizontal(|ui| {
            ui.add_space(m.space_l);
            row_label(ui, "Frequency:", m.text_field_small_width);
            value_field(ui, &mut v[dehummer::FREQUENCY], 20.0..=20_000.0, "Hz", 1);
            ui.add_space(m.space_s);
            row_label(ui, "Q:", m.nav_height);
            value_field(ui, &mut v[dehummer::Q], 30.0..=3000.0, "", 1);
            ui.add_space(m.space_s);
            row_label(ui, "Gain:", m.text_field_compact_width);
            value_field(ui, &mut v[dehummer::GAIN_DB], -80.0..=5.0, "dB", 1);
        });
    });

    ui.add_space(m.space_6);
    ui.horizontal(|ui| {
        row_label(ui, "Number of Harmonics:", LABEL_W);
        count_menu(ui, "dehummer_harmonics", &mut v[dehummer::HARMONICS], 1, 8);
    });
    slider_row(ui, "Harmonic Slope:", LABEL_W, &mut v[dehummer::SLOPE], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], "%", 0);
    ui.horizontal(|ui| {
        ui.add_space(CHECK_INDENT);
        toggle(ui, &mut v[dehummer::HUM_ONLY], "Output Hum Only");
    });
}
