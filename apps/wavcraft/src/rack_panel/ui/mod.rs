//! egui rendering for the Effects Rack panel ([`RackPanel::show`] and slot rows).

mod slot;

use wavcraft_core::presets::RACK;
use wavcraft_core::rack::GAIN_DB;

use crate::confirm_delete::confirm_delete;
use crate::theme;
use crate::v1::{self, Feature};

use super::{RackPanel, Request};

impl RackPanel {
    /// Draw the rack into the docked panel `ui`. `playing` labels the Preview button; `can_apply`
    /// enables Apply.
    pub fn show(&mut self, ui: &mut egui::Ui, playing: bool, can_apply: bool) {
        // Top row: Presets selector & Save/Load/Delete.
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(theme::metrics().rack_preset_name_width).hint_text("preset"));
            let named = !self.name.trim().is_empty();
            if ui.add_enabled(named, egui::Button::new("Save rack").small()).on_hover_text("Save current rack as preset").clicked() {
                self.note = self.preset_cmd("save", RACK, &self.name.clone(), &mut None);
            }
            ui.menu_button("Load rack", |ui| {
                let names = self.presets().and_then(|p| p.list(RACK)).unwrap_or_default();
                if names.is_empty() {
                    ui.weak("No saved racks");
                }
                for n in names {
                    if ui.button(&n).clicked() {
                        self.note = self.preset_cmd("load", RACK, &n, &mut None);
                        ui.close();
                    }
                }
            });
            ui.menu_button("Delete rack", |ui| {
                let names = self.presets().and_then(|p| p.list(RACK)).unwrap_or_default();
                if names.is_empty() {
                    ui.weak("No saved racks");
                }
                for n in names {
                    if ui.button(&n).clicked() {
                        self.pending_delete = Some(n.clone());
                        ui.close();
                    }
                }
            });
        });
        self.confirm_delete_rack(ui.ctx());
        // The reply stands by the preset row that asked for it; a failure in the alert colour.
        if !self.note.is_empty() {
            let (text, failed) = note_text(&self.note);
            if failed {
                ui.colored_label(theme::pal().alert, text);
            } else {
                ui.weak(text);
            }
        }
        ui.separator();

        // Numbered slot list with green power toggle LEDs.
        // Keep enough reserve for index, power LED, Edit and "..." buttons so picking an effect
        // can never widen the left sidebar beyond its user-chosen width.
        let avail_w = ui.available_width();
        for i in 0..self.config.slots.len() {
            self.slot_row(ui, i, avail_w);
        }
        ui.separator();

        // Bottom I/O gain + Dry/Wet Mix + Master power / Preview / Apply.
        egui::Grid::new("rack_levels").num_columns(2).spacing([6.0, 3.0]).show(ui, |ui| {
            ui.weak("Input:");
            ui.add(egui::Slider::new(&mut self.config.input_db, GAIN_DB.0..=GAIN_DB.1).suffix(" dB").clamping(egui::SliderClamping::Always));
            ui.end_row();
            ui.weak("Output:");
            ui.add(egui::Slider::new(&mut self.config.output_db, GAIN_DB.0..=GAIN_DB.1).suffix(" dB").clamping(egui::SliderClamping::Always));
            ui.end_row();
            ui.weak("Mix:");
            ui.add(egui::Slider::new(&mut self.config.mix_pct, 0.0..=100.0).suffix(" %").clamping(egui::SliderClamping::Always));
            ui.end_row();
        });
        ui.add_space(theme::metrics().space_s);
        ui.horizontal(|ui| {
            let pwr_fill = if self.config.power { theme::pal().ok } else { theme::pal().button_off };
            let pwr_fg = if self.config.power { theme::pal().on_ok } else { theme::pal().text_dim };
            if ui
                .add(egui::Button::new(egui::RichText::new("Power").color(pwr_fg)).small().fill(pwr_fill))
                .on_hover_text("Toggle Effects Rack master power")
                .clicked()
            {
                self.config.power = !self.config.power;
            }
            if ui.add(egui::Button::new(if playing { "■ Stop" } else { "▶ Preview" }).small()).on_hover_text("Play with the rack on").clicked() {
                self.requests.push(Request::TogglePlay);
            }
            if ui
                .add_enabled(can_apply, egui::Button::new("Apply").small())
                .on_hover_text("Process the selection (the whole file when none) as one step, then reset the rack to bypass")
                .clicked()
            {
                self.requests.push(Request::Apply);
            }
        });
        if v1::offered(Feature::Plugins) {
            ui.horizontal(|ui| {
                let scanning = self.scan.is_some();
                if ui
                    .add_enabled(!scanning, egui::Button::new("Scan VST3").small())
                    .on_hover_text("Look for VST3 effects in the standard folders (in separate processes)")
                    .clicked()
                {
                    self.note = match self.start_scan() {
                        Ok(()) => "Scanning for VST3 plugins…".to_string(),
                        Err(e) => format!("ERR {e}"),
                    };
                }
                ui.weak(if scanning { "scanning…".to_string() } else { format!("{} VST3", wavcraft_core::vst3::found().len()) });
            });
        }
    }

    /// Ask before the rack named by Delete rack goes; there is no undo.
    fn confirm_delete_rack(&mut self, ctx: &egui::Context) {
        let Some(name) = self.pending_delete.clone() else { return };
        let Some(delete) = confirm_delete(ctx, "dialog.delete_rack.body", &name) else { return };
        if delete {
            self.note = self.preset_cmd("delete", RACK, &name, &mut None);
        }
        self.pending_delete = None;
    }
}

/// A note as the panel shows it, without its control-channel `OK ` or `ERR ` word, and whether it
/// is a failure.
fn note_text(note: &str) -> (&str, bool) {
    match note.strip_prefix("ERR ") {
        Some(why) => (why, true),
        None => (note.strip_prefix("OK ").unwrap_or(note), false),
    }
}
