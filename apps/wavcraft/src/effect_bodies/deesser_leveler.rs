//! Effect dialog bodies for DeEsser and Speech Volume Leveler.

use egui::{Align2, FontId, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::widgets::toggle;
use super::{GRAPH_H, LABEL_W};
use crate::effect_frame::{freq_grid, group, hz_x, row_label, slider_row, value_field, x_hz};
use crate::theme;

/// DeEsser: a frequency graph with the processed band shaded (drag to move it), Mode, Threshold,
/// Amount, Center Frequency, Bandwidth and Output Sibilance Only, beside a Gain Reduction scale.
pub(super) fn deesser(ui: &mut Ui, v: &mut [f64]) {
    let pal = theme::pal();
    let m = theme::metrics();
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(m.shortcuts_dialog_width), GRAPH_H), Sense::click_and_drag());
    let plot = Rect::from_min_max(rect.min + vec2(m.space_s, m.space_s), rect.max - vec2(m.nav_height, m.control_height));
    if let Some(p) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked())
    {
        v[0] = (x_hz(p.x, plot) / 100.0).round().clamp(10.0, 160.0) * 100.0;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(plot, 0.0, pal.background);
    freq_grid(&painter, plot);
    let font = FontId::proportional(m.text_9);
    for db in (0..=120).step_by(10) {
        let y = plot.top() + plot.height() * db as f32 / 120.0;
        painter.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, pal.grid));
        painter.text(
            pos2(plot.right() + 4.0, y),
            Align2::LEFT_CENTER,
            if db == 0 { "dB".to_string() } else { format!("-{db}") },
            font.clone(),
            pal.text_dim,
        );
    }
    let (lo, hi) = ((v[0] - v[4] / 2.0).max(20.0), (v[0] + v[4] / 2.0).min(20_000.0));
    let band = Rect::from_x_y_ranges(hz_x(lo, plot)..=hz_x(hi, plot), plot.y_range());
    painter.rect_filled(band, 0.0, pal.range_fill);
    for x in [band.left(), band.right()] {
        painter.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], Stroke::new(2.0, pal.text_strong));
    }
    ui.add_space(m.space_6);
    let half_label = LABEL_W * 0.5;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                row_label(ui, "Mode:", LABEL_W);
                if ui.radio(v[3] >= 0.5, "Broadband").clicked() {
                    v[3] = 1.0;
                }
                if ui.radio(v[3] < 0.5, "Multiband").clicked() {
                    v[3] = 0.0;
                }
            });
            slider_row(ui, "Threshold:", LABEL_W, &mut v[1], -80.0..=0.0, &[-80.0, -60.0, -40.0, -20.0, 0.0], "dB", 1);
            slider_row(ui, "Amount:", LABEL_W, &mut v[2], 0.0..=40.0, &[0.0, 10.0, 20.0, 30.0, 40.0], "dB", 1);
            ui.horizontal(|ui| {
                row_label(ui, "Center Frequency:", LABEL_W);
                value_field(ui, &mut v[0], 1000.0..=16000.0, "Hz", 0);
            });
            ui.horizontal(|ui| {
                row_label(ui, "Bandwidth:", LABEL_W);
                value_field(ui, &mut v[4], 0.0..=12000.0, "Hz", 0);
            });
            ui.horizontal(|ui| {
                ui.add_space(half_label);
                let mut only = v[5] >= 0.5;
                if ui.checkbox(&mut only, "Output Sibilance Only").changed() {
                    v[5] = if only { 1.0 } else { 0.0 };
                }
            });
        });
        ui.add_space(m.space_l);
        ui.vertical(|ui| {
            ui.add(egui::Label::new(egui::RichText::new("Gain Reduction").color(pal.text_dim)).wrap_mode(egui::TextWrapMode::Extend));
            gain_reduction_scale(ui);
        });
    });
}

/// An empty gain-reduction meter scale, 0 to -24 dB (the reading comes with the live meter).
fn gain_reduction_scale(ui: &mut Ui) {
    let pal = theme::pal();
    let m = theme::metrics();
    let (rect, _) = ui.allocate_exact_size(vec2(m.text_field_compact_width, m.text_field_name_width), Sense::hover());
    let rect = rect.shrink2(vec2(0.0, m.space_6));
    let bar = Rect::from_min_size(rect.min, vec2(m.mixer_meter_width, rect.height()));
    let painter = ui.painter_at(rect.expand(6.0));
    painter.rect_filled(bar, 0.0, pal.black);
    painter.rect_stroke(bar, 0.0, Stroke::new(1.0, pal.hairline), StrokeKind::Inside);
    for (k, db) in [0, -6, -12, -18, -24].into_iter().enumerate() {
        let y = rect.top() + rect.height() * k as f32 / 4.0;
        painter.text(pos2(bar.right() + 4.0, y), Align2::LEFT_CENTER, db.to_string(), FontId::proportional(m.text_9), pal.text_dim);
    }
}

/// Speech Volume Leveler: Target Volume Level and Leveling Amount, then the Advanced Settings
/// (Target Dynamic Range, Boost Low Signals, Compressor with its Threshold, Noise Gate with its
/// Noise Offset).
pub(super) fn speech_leveler(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::speech_leveler::{BOOST_LOW, COMP_THRESHOLD, COMPRESSOR, DYNAMIC_RANGE, GATE_OFFSET, NOISE_GATE};
    const W: f32 = 150.0;
    let half_w = W * 0.5;
    slider_row(ui, "Target Volume Level:", W, &mut v[0], -40.0..=0.0, &[-40.0, -30.0, -20.0, -10.0, 0.0], "dB", 1);
    slider_row(ui, "Leveling Amount:", W, &mut v[1], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], "%", 0);
    group(ui, "Advanced Settings", |ui| {
        slider_row(ui, "Target Dynamic Range:", W, &mut v[DYNAMIC_RANGE], 0.0..=100.0, &[0.0, 50.0, 100.0], "dB", 1);
        ui.horizontal(|ui| {
            ui.add_space(half_w);
            toggle(ui, &mut v[BOOST_LOW], "Boost Low Signals");
        });
        ui.horizontal(|ui| {
            ui.add_space(half_w);
            toggle(ui, &mut v[COMPRESSOR], "Compressor");
        });
        let comp = v[COMPRESSOR] >= 0.5;
        ui.add_enabled_ui(comp, |ui| {
            slider_row(ui, "Threshold:", W, &mut v[COMP_THRESHOLD], -20.0..=0.0, &[-20.0, -15.0, -10.0, -5.0, 0.0], "dB", 1);
        });
        ui.horizontal(|ui| {
            ui.add_space(half_w);
            toggle(ui, &mut v[NOISE_GATE], "Noise Gate");
        });
        let gate = v[NOISE_GATE] >= 0.5;
        ui.add_enabled_ui(gate, |ui| {
            slider_row(ui, "Noise Offset:", W, &mut v[GATE_OFFSET], 0.0..=25.0, &[0.0, 5.0, 10.0, 15.0, 20.0, 25.0], "dB", 1);
        });
    });
}
