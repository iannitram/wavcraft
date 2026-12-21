//! Effect dialog body for Dynamics.

use egui::Ui;

use super::widgets::{knob, toggle};
use crate::effect_frame::group;

/// Dynamics: AutoGate, Compressor, Expander and Limiter side by side, each switched by its box,
/// with Audition's knobs.
pub(super) fn dynamics(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::dynamics::{AUTOGATE_DB, COMP_ON, EXPAND_ON, GATE_ATTACK, GATE_HOLD, GATE_ON, GATE_RELEASE, LIMIT_ON, LIMIT_RELEASE};
    ui.horizontal_top(|ui| {
        group(ui, "", |ui| {
            toggle(ui, &mut v[GATE_ON], "AutoGate");
            ui.add_enabled_ui(v[GATE_ON] >= 0.5, |ui| {
                ui.horizontal(|ui| {
                    knob(ui, "Threshold", &mut v[AUTOGATE_DB], -80.0..=0.0, "dB", 1, false);
                    knob(ui, "Attack", &mut v[GATE_ATTACK], 0.1..=200.0, "ms", 1, true);
                });
                ui.horizontal(|ui| {
                    knob(ui, "Release", &mut v[GATE_RELEASE], 1.0..=2000.0, "ms", 1, true);
                    knob(ui, "Hold", &mut v[GATE_HOLD], 0.1..=1000.0, "ms", 1, true);
                });
            });
        });
        group(ui, "", |ui| {
            toggle(ui, &mut v[COMP_ON], "Compressor");
            ui.add_enabled_ui(v[COMP_ON] >= 0.5, |ui| {
                ui.horizontal(|ui| {
                    knob(ui, "Threshold", &mut v[2], -60.0..=0.0, "dB", 1, false);
                    knob(ui, "Ratio", &mut v[3], 1.0..=20.0, "", 1, true);
                });
                ui.horizontal(|ui| {
                    knob(ui, "Attack", &mut v[6], 0.1..=200.0, "ms", 1, true);
                    knob(ui, "Release", &mut v[7], 5.0..=2000.0, "ms", 1, true);
                });
                knob(ui, "MakeUp", &mut v[9], -12.0..=24.0, "dB", 1, false);
            });
        });
        group(ui, "", |ui| {
            toggle(ui, &mut v[EXPAND_ON], "Expander");
            ui.add_enabled_ui(v[EXPAND_ON] >= 0.5, |ui| {
                ui.horizontal(|ui| {
                    knob(ui, "Threshold", &mut v[0], -80.0..=0.0, "dB", 1, false);
                    knob(ui, "Ratio", &mut v[1], 1.0..=20.0, "", 1, true);
                });
            });
            ui.separator();
            toggle(ui, &mut v[LIMIT_ON], "Limiter");
            ui.add_enabled_ui(v[LIMIT_ON] >= 0.5, |ui| {
                ui.horizontal(|ui| {
                    knob(ui, "Threshold", &mut v[5], -60.0..=0.0, "dB", 1, false);
                    knob(ui, "Release", &mut v[LIMIT_RELEASE], 5.0..=2000.0, "ms", 1, true);
                });
            });
        });
    });
}
