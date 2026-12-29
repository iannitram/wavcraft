//! The Vocal Enhancer dialog body: its one setting, the mode, as three buttons in a row.

use egui::Ui;
use wavcraft_core::effects::vocal_enhancer::{MODE, MODES};

pub(super) fn vocal_enhancer(ui: &mut Ui, v: &mut [f64]) {
    ui.horizontal(|ui| {
        for (n, name) in MODES.iter().enumerate() {
            ui.radio_value(&mut v[MODE], n as f64, *name);
        }
    });
}
