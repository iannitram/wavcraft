//! Effect dialog bodies for Pitch Shifter and Guitar Suite.

use egui::Ui;

use super::widgets::{choice_menu, toggle};
use crate::effect_frame::{SLIDER_W, group, row_label, slider_row, tick_slider, value_field};
use crate::theme;

/// Pitch Shifter: Pitch Transpose (Semi-tones, Cents and the Ratio), then Precision and Pitch
/// Settings, greyed out: WavCraft's shifter has one quality and sets its own splicing.
pub(super) fn pitch_shift(ui: &mut Ui, v: &mut [f64]) {
    let pal = theme::pal();
    group(ui, "Pitch Transpose", |ui| {
        slider_row(ui, "Semi-tones:", 80.0, &mut v[0], -24.0..=24.0, &[-20.0, -10.0, 0.0, 10.0, 20.0], "", 0);
        slider_row(ui, "Cents:", 80.0, &mut v[1], -100.0..=100.0, &[-100.0, -50.0, 0.0, 50.0, 100.0], "", 0);
        ui.horizontal(|ui| {
            row_label(ui, "Ratio:", 80.0);
            let ratio = 2f64.powf(v[0] / 12.0 + v[1] / 1200.0);
            ui.label(egui::RichText::new(format!("{ratio:.4}")).color(pal.timecode));
        });
    });
    ui.horizontal(|ui| {
        ui.add_enabled_ui(false, |ui| {
            group(ui, "Precision", |ui| {
                let _ = ui.radio(false, "Low Precision");
                let _ = ui.radio(false, "Medium Precision");
                let _ = ui.radio(true, "High Precision");
            });
            group(ui, "Pitch Settings", |ui| {
                ui.label("Splicing Frequency: auto");
                ui.label("Overlapping: auto");
                let mut d = true;
                ui.checkbox(&mut d, "Use appropriate default settings");
            });
        })
        .response
        .on_disabled_hover_text("WavCraft's Pitch Shifter sets its own precision and splicing");
    });
}

/// Guitar Suite: Compressor and Filter on the left, Distortion, Amplifier and Mix on the right,
/// each box with its Bypass.
pub(super) fn guitar_suite(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::guitar_suite::*;
    const W: f32 = 80.0;
    let pct = [0.0, 20.0, 40.0, 60.0, 80.0, 100.0];
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            group(ui, "Compressor", |ui| {
                slider_row(ui, "Amount:", W, &mut v[COMP_AMOUNT], 0.0..=100.0, &pct, "%", 0);
                toggle(ui, &mut v[COMP_BYPASS], "Bypass");
            });
            group(ui, "Filter", |ui| {
                ui.horizontal(|ui| {
                    row_label(ui, "Filter:", W);
                    choice_menu(ui, "gs_filter", &mut v[FILTER], &FILTERS);
                });
                ui.horizontal(|ui| {
                    row_label(ui, "Type:", W);
                    choice_menu(ui, "gs_filter_type", &mut v[FILTER_TYPE], &FILTER_TYPES);
                });
                ui.horizontal(|ui| {
                    row_label(ui, "Frequency:", W);
                    tick_slider(ui, &mut v[FILTER_FREQ], 20.0..=20_000.0, &[20.0, 200.0, 2000.0, 20_000.0], SLIDER_W, true);
                    value_field(ui, &mut v[FILTER_FREQ], 20.0..=20_000.0, "Hz", 0);
                });
                slider_row(ui, "Resonance:", W, &mut v[FILTER_RES], 0.0..=100.0, &pct, "%", 0);
                toggle(ui, &mut v[FILTER_BYPASS], "Bypass");
            });
        });
        ui.vertical(|ui| {
            group(ui, "Distortion", |ui| {
                ui.horizontal(|ui| {
                    row_label(ui, "Type:", W);
                    choice_menu(ui, "gs_dist", &mut v[DIST_TYPE], &DISTORTIONS);
                });
                slider_row(ui, "Amount:", W, &mut v[DIST_AMOUNT], 0.0..=100.0, &pct, "%", 0);
                toggle(ui, &mut v[DIST_BYPASS], "Bypass");
            });
            group(ui, "Amplifier", |ui| {
                ui.horizontal(|ui| {
                    row_label(ui, "Box:", W);
                    choice_menu(ui, "gs_box", &mut v[BOX], &BOXES);
                });
                toggle(ui, &mut v[BOX_BYPASS], "Bypass");
            });
            group(ui, "Mix", |ui| {
                slider_row(ui, "Amount:", W, &mut v[MIX], 0.0..=100.0, &pct, "%", 0);
            });
        });
    });
}
