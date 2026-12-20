//! egui rendering for the Effects Rack panel ([`RackPanel::show`] and slot rows).

use wavcraft_core::effects;
use wavcraft_core::presets::RACK;
use wavcraft_core::rack::GAIN_DB;

use crate::theme;
use crate::v1::{self, Feature};

use super::{RackPanel, Request, slot_effects, slot_plugins};

impl RackPanel {
    /// Draw the rack into the docked panel `ui`. `playing` labels the Preview button; `can_apply`
    /// enables Apply.
    pub fn show(&mut self, ui: &mut egui::Ui, playing: bool, can_apply: bool) {
        // Top row: Presets selector & Save/Load/Delete.
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(theme::metrics().rack_preset_name_width).hint_text("preset"));
            if ui.small_button("Save rack").on_hover_text("Save current rack as preset").clicked() {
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
                        self.note = self.preset_cmd("delete", RACK, &n, &mut None);
                        ui.close();
                    }
                }
            });
        });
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
            let pwr_fg = if self.config.power { theme::pal().white } else { theme::pal().text_dim };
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
                        Err(e) => e,
                    };
                }
                ui.weak(if scanning { "scanning…".to_string() } else { format!("{} VST3", wavcraft_core::vst3::found().len()) });
            });
        }
        if !self.note.is_empty() {
            ui.weak(&self.note);
        }
    }

    fn slot_row(&mut self, ui: &mut egui::Ui, i: usize, avail_w: f32) {
        let current = self.config.slots[i].effect.clone();
        let has_fx = current.is_some();
        let enabled = self.config.slots[i].enabled;
        let effect = current.as_deref().and_then(effects::find);
        let reserve = if effect.is_some() { 156.0 } else { 118.0 };
        let slot_w = (avail_w - reserve).clamp(56.0, 260.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add_sized([16.0, 18.0], egui::Label::new(egui::RichText::new(format!("{}", i + 1)).weak().monospace()));
            let lit = has_fx && enabled && self.config.power;
            let led_fill = if lit { theme::pal().ok } else { theme::pal().button_off };
            let led_fg = if lit { theme::pal().white } else { theme::pal().text_dim };
            if ui
                .add_sized([18.0, 18.0], egui::Button::new(egui::RichText::new(if enabled { "I" } else { "O" }).small().color(led_fg)).fill(led_fill))
                .on_hover_text("Toggle effect slot bypass")
                .clicked()
            {
                self.config.slots[i].enabled = !enabled;
            }
            let shown = current
                .as_deref()
                .map_or("(empty)", |c| effects::find(c).map_or(c.strip_prefix(wavcraft_core::vst3::PREFIX).unwrap_or(c), |e| e.name()));
            let plugins = slot_plugins(v1::RELEASE);
            let mut pick = None;
            egui::ComboBox::from_id_salt(("rack_slot", i)).selected_text(shown).width(slot_w).show_ui(ui, |ui| {
                if ui.selectable_label(current.is_none(), "(empty)").clicked() {
                    pick = Some(None);
                }
                for e in slot_effects(v1::RELEASE) {
                    if ui.selectable_label(current.as_deref() == Some(e.id()), e.name()).clicked() {
                        pick = Some(Some(e.id().to_string()));
                    }
                }
                if !plugins.is_empty() {
                    ui.separator();
                    ui.label("VST3 plugins");
                }
                for spec in plugins {
                    let name = spec.strip_prefix(wavcraft_core::vst3::PREFIX).unwrap_or(&spec).to_string();
                    if ui.selectable_label(current.as_deref() == Some(spec.as_str()), name).clicked() {
                        pick = Some(Some(spec));
                    }
                }
            });
            match pick {
                Some(None) => {
                    let _ = self.config.clear_slot(i);
                }
                Some(Some(id)) if current.as_deref() != Some(id.as_str()) => {
                    if let Err(e) = self.config.set_slot(i, &id, None) {
                        self.note = format!("ERR {e}");
                    }
                }
                _ => {}
            }
            let effect = self.config.slots[i].effect.as_deref().and_then(effects::find);
            if ui
                .add_enabled(effect.is_some_and(|e| !e.parameters().is_empty()), egui::Button::new("Edit").small())
                .on_hover_text("Open effect parameters")
                .clicked()
            {
                self.requests.push(Request::EditSlot(i));
            }
            if let Some(e) = effect {
                ui.menu_button("...", |ui| {
                    if ui.button("Save preset").clicked() {
                        let params = self.config.slots[i].params.clone();
                        self.note = match self.presets().and_then(|p| p.save_effect(e.id(), &self.name, &params)) {
                            Ok(()) => format!("saved {} preset {:?}", e.name(), self.name),
                            Err(why) => why,
                        };
                        ui.close();
                    }
                    for n in self.presets().and_then(|p| p.list(e.id())).unwrap_or_default() {
                        if ui.button(&n).clicked() {
                            match self.presets().and_then(|p| p.load_effect(e.id(), &n)) {
                                Ok(v) => {
                                    self.config.slots[i].params = v;
                                    self.note = format!("loaded {} preset {n:?}", e.name());
                                }
                                Err(why) => self.note = why,
                            }
                            ui.close();
                        }
                    }
                });
            }
        });
    }
}
