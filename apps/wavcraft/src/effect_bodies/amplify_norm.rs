//! Effect dialog bodies for Amplify, Channel Mixer, and Normalize.

use egui::Ui;

use super::BodyState;
use crate::effect_frame::{SLIDER_W, group, row_label, slider_row, tick_slider, value_field};
use crate::theme;

/// Amplify: a Gain box with one slider per channel (-80 to +40 dB) and Link Sliders.
pub(super) fn amplify(ui: &mut Ui, v: &mut [f64], channels: usize) {
    const LABELS: [f64; 7] = [-80.0, -60.0, -40.0, -20.0, 0.0, 20.0, 40.0];
    let linked = v[2] >= 0.5;
    group(ui, "Gain", |ui| {
        let rows: &[(usize, &str)] = if channels == 1 { &[(0, "1")] } else { &[(0, "Left"), (1, "Right")] };
        for &(i, label) in rows {
            let before = v[i];
            slider_row(ui, label, 44.0, &mut v[i], -80.0..=40.0, &LABELS, "dB", 1);
            if linked && v[i] != before {
                let other = 1 - i;
                v[other] = v[i];
            }
        }
        let mut link = linked;
        if ui.checkbox(&mut link, "Link Sliders").changed() {
            v[2] = if link { 1.0 } else { 0.0 };
            if link {
                v[1] = v[0];
            }
        }
    });
}

/// Channel Mixer: tabs for the output channel, a 0-100 % slider per input channel and an Invert
/// box (a negative share).
pub(super) fn channel_mixer(ui: &mut Ui, v: &mut [f64], state: &mut BodyState) {
    let pal = theme::pal();
    let m = theme::metrics();
    group(ui, "", |ui| {
        ui.horizontal(|ui| {
            for (t, name) in ["L", "R"].into_iter().enumerate() {
                if ui.selectable_label(state.mixer_tab == t, name).clicked() {
                    state.mixer_tab = t;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Input Channel").color(pal.text_dim));
            ui.add_space(SLIDER_W - m.divider_corner_hit_size);
            ui.label(egui::RichText::new("Invert").color(pal.text_dim));
        });
        let base = state.mixer_tab.min(1) * 2;
        for (k, name) in ["L", "R"].into_iter().enumerate() {
            let i = base + k;
            ui.horizontal(|ui| {
                row_label(ui, name, 20.0);
                let mut share = v[i].abs();
                let mut invert = v[i].is_sign_negative();
                let a = tick_slider(ui, &mut share, 0.0..=100.0, &[0.0, 50.0, 100.0], SLIDER_W, false).changed();
                let b = value_field(ui, &mut share, 0.0..=100.0, "%", 2).changed();
                let c = ui.checkbox(&mut invert, "").changed();
                if a || b || c {
                    v[i] = if invert { -share } else { share };
                }
            });
        }
    });
}

/// Audition's Normalize dialog (a process effect: no presets, no preview): Normalize To with %
/// or dB, Normalize All Channels Equally and DC Bias Adjust.
pub fn normalize(ui: &mut Ui, v: &mut [f64]) {
    if v.len() < 5 {
        return;
    }
    let pal = theme::pal();
    ui.horizontal(|ui| {
        let mut on = true;
        ui.add_enabled(false, egui::Checkbox::new(&mut on, ""));
        ui.label("Normalize To:");
        if v[2] < 0.5 {
            value_field(ui, &mut v[0], 0.1..=100.0, "", 1);
        } else {
            value_field(ui, &mut v[1], -60.0..=0.0, "", 1);
        }
        if ui.radio(v[2] < 0.5, "%").clicked() {
            v[2] = 0.0;
        }
        if ui.radio(v[2] >= 0.5, "dB").clicked() {
            v[2] = 1.0;
        }
    });
    let mut equally = v[3] >= 0.5;
    if ui.checkbox(&mut equally, "Normalize All Channels Equally").changed() {
        v[3] = if equally { 1.0 } else { 0.0 };
    }
    ui.horizontal(|ui| {
        let mut dc = v[4] >= 0.5;
        if ui.checkbox(&mut dc, "DC Bias Adjust:").changed() {
            v[4] = if dc { 1.0 } else { 0.0 };
        }
        ui.label(egui::RichText::new("0.0 %").color(if dc { pal.timecode } else { pal.text_faint }));
    });
}
