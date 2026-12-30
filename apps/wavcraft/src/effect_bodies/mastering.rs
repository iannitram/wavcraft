//! Bespoke Audition-style dialog body for the Mastering effect.

use egui::{Ui, vec2};
use wavcraft_core::effects::mastering;

use super::widgets::toggle;
use crate::effect_frame::{SLIDER_W, group, row_label, tick_slider, value_field};
use crate::theme;

mod eq_graph;

/// Equalizer band descriptors: `(label, enable_idx, freq_idx, gain_idx, q_idx)`.
const BANDS: [(&str, usize, usize, usize, usize); 3] = [
    ("Low Shelf Enable", mastering::LOW_ON, mastering::LOW_FREQ_HZ, mastering::LOW_GAIN_DB, mastering::LOW_Q),
    ("Peaking Enable", mastering::PEAK_ON, mastering::PEAK_FREQ_HZ, mastering::PEAK_GAIN_DB, mastering::PEAK_Q),
    ("High Shelf Enable", mastering::HIGH_ON, mastering::HIGH_FREQ_HZ, mastering::HIGH_GAIN_DB, mastering::HIGH_Q),
];

/// Mastering dialog body: Equalizer (graph + 3 switchable bands) on the left; Reverb, Exciter,
/// Widener, Loudness Maximizer and Output Gain stacked on the right.
pub(super) fn mastering(ui: &mut Ui, v: &mut [f64]) {
    let m = theme::metrics();
    let right_label_w = m.text_field_tiny_width;
    ui.horizontal_top(|ui| {
        group(ui, "Equalizer", |ui| {
            eq_graph::eq_graph(ui, v);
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
