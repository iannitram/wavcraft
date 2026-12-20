//! Single slot row rendering (power LED, effect/VST3 selector, Edit button, and preset menu) for the Effects Rack.

use wavcraft_core::effects;

use crate::theme;
use crate::v1;

use super::super::{RackPanel, Request, slot_effects, slot_plugins};

impl RackPanel {
    /// Draws one numbered slot row in the Effects Rack, clamping the picker width to `avail_w`.
    pub(super) fn slot_row(&mut self, ui: &mut egui::Ui, i: usize, avail_w: f32) {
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
