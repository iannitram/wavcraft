//! View-menu entries for frequency scale and spectral display options.

use wavcraft_core::actions::{self, ActionId};
use wavcraft_core::freq_axis::{FreqAxis, Scale};
use wavcraft_core::i18n::tr;
use wavcraft_core::settings::SpecWindow;
use wavcraft_core::shortcuts::Command;

use super::super::WaveApp;
use crate::menu_edges::EdgedUi;

/// Decibel ranges the View menu offers (inside the preference's limits).
const RANGES_DB: [u32; 7] = [40, 60, 80, 100, 120, 140, 160];

impl WaveApp {
    /// View > Frequency scale (linear, logarithmic above 1 kHz, fully logarithmic) and Reset
    /// frequency range.
    pub(in crate::app) fn frequency_scale_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Frequency scale", |ui| {
            let current = self.freq_axis().scale();
            for (scale, name) in [(Scale::Linear, "Linear"), (Scale::LogPartial, "Logarithmic (above 1 kHz)"), (Scale::LogFull, "Logarithmic (full)")]
            {
                if ui.menu_radio(current == scale, name).clicked() {
                    let axis = self.freq_axis().with_scale_kind(scale, self.rate());
                    self.set_freq_axis(axis);
                    ui.close();
                }
            }
            ui.separator();
            let mac = cfg!(target_os = "macos");
            for id in
                [ActionId::SpectralScaleMoreLog, ActionId::SpectralScaleMoreLinear, ActionId::SpectralScaleFullLog, ActionId::SpectralScaleFullLinear]
            {
                let label = tr(&format!("action.{}", actions::action(id).name));
                let keys = self.keymap.menu_text(Command::Action(id), mac);
                if ui.add_enabled(self.doc.is_some(), egui::Button::new(label).shortcut_text(keys)).clicked() {
                    self.step_freq_scale(id);
                    ui.close();
                }
            }
        });
        if ui.button("Reset frequency range").on_hover_text("Show the whole frequency range (or double-click the frequency ruler)").clicked() {
            self.set_freq_axis(FreqAxis::full_scale(self.freq_axis().scale(), self.rate()));
        }
    }

    /// View › Spectral display: resolution, window and decibel range.
    pub(in crate::app) fn spectral_menu(&mut self, ui: &mut egui::Ui) {
        let mac = cfg!(target_os = "macos");
        ui.menu_button("Spectral display", |ui| {
            let up = self.keymap.menu_text(Command::Action(ActionId::SpectralResolutionUp), mac);
            let down = self.keymap.menu_text(Command::Action(ActionId::SpectralResolutionDown), mac);
            if ui.add(egui::Button::new("Resolution up").shortcut_text(up)).clicked() {
                self.step_resolution(1);
            }
            if ui.add(egui::Button::new("Resolution down").shortcut_text(down)).clicked() {
                self.step_resolution(-1);
            }
            ui.label(format!("FFT size {}", self.settings.spec_resolution));
            ui.separator();
            for w in SpecWindow::ALL.iter().copied() {
                if ui.menu_radio(self.settings.spec_window == w, w.name()).clicked() {
                    self.settings.spec_window = w;
                    self.spectral_changed();
                }
            }
            ui.separator();
            for db in RANGES_DB {
                if ui.menu_radio(self.settings.spec_db_range == db, format!("{db} dB range")).clicked() {
                    self.settings.spec_db_range = db;
                    self.spectral_changed();
                }
            }
        });
    }
}
