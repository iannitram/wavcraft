use egui::Ui;
use wavcraft_core::effects;
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::ClipId;
use wavcraft_core::rack::GAIN_DB;

use super::state::{MtRackAction, MtRackState};
use crate::rack_panel::slot_effects;
use crate::theme;
use crate::v1;

impl MtRackState {
    pub(super) fn show_clip_fx(&mut self, ui: &mut Ui, mt: &Multitrack, sel_clips: &[ClipId], playing: bool) {
        let pal = theme::pal();
        let valid_clips: Vec<ClipId> = sel_clips.iter().copied().filter(|c| mt.clip(*c).is_some_and(|x| x.is_audio())).collect();
        let clip_label = match valid_clips.len() {
            0 => "(no audio clip selected)".to_string(),
            1 => mt.clip(valid_clips[0]).map_or_else(|| "Clip".to_string(), |c| format!("Clip: {}", c.name)),
            n => format!("{n} selected clips"),
        };
        ui.label(egui::RichText::new(clip_label).strong().color(if valid_clips.is_empty() { pal.text_dim } else { pal.accent }));
        ui.separator();

        let slot_w = (ui.available_width() - 108.0).clamp(64.0, 260.0);
        for i in 0..self.clip_rack.slots.len() {
            self.clip_slot_row(ui, i, slot_w);
        }
        ui.separator();
        egui::Grid::new("mt_clip_rack_levels").num_columns(2).spacing([6.0, 3.0]).show(ui, |ui| {
            ui.weak("Input:");
            ui.add(egui::Slider::new(&mut self.clip_rack.input_db, GAIN_DB.0..=GAIN_DB.1).suffix(" dB").clamping(egui::SliderClamping::Always));
            ui.end_row();
            ui.weak("Output:");
            ui.add(egui::Slider::new(&mut self.clip_rack.output_db, GAIN_DB.0..=GAIN_DB.1).suffix(" dB").clamping(egui::SliderClamping::Always));
            ui.end_row();
            ui.weak("Mix:");
            ui.add(egui::Slider::new(&mut self.clip_rack.mix_pct, 0.0..=100.0).suffix(" %").clamping(egui::SliderClamping::Always));
            ui.end_row();
        });
        ui.add_space(theme::metrics().space_s);
        ui.horizontal(|ui| {
            let pwr_fill = if self.clip_rack.power { pal.ok } else { pal.button_off };
            let pwr_fg = if self.clip_rack.power { pal.white } else { pal.text_dim };
            if ui
                .add(egui::Button::new(egui::RichText::new("Power").color(pwr_fg)).small().fill(pwr_fill))
                .on_hover_text("Toggle Clip Effects rack power")
                .clicked()
            {
                self.clip_rack.power = !self.clip_rack.power;
            }
            if ui
                .add(egui::Button::new(if playing { "\u{25A0} Stop" } else { "\u{25B6} Preview" }).small())
                .on_hover_text("Play Multitrack session")
                .clicked()
            {
                self.actions.push(MtRackAction::TogglePlay);
            }
            let can_apply = !valid_clips.is_empty() && self.clip_rack.is_active();
            if ui
                .add_enabled(can_apply, egui::Button::new("Apply").small())
                .on_hover_text("Process selected Multitrack clip(s) through this rack (Undoable)")
                .clicked()
            {
                self.actions.push(MtRackAction::ApplyClipRack);
            }
        });
    }

    fn clip_slot_row(&mut self, ui: &mut Ui, i: usize, slot_w: f32) {
        let pal = theme::pal();
        let current = self.clip_rack.slots[i].effect.clone();
        let has_fx = current.is_some();
        let enabled = self.clip_rack.slots[i].enabled;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add_sized([16.0, 18.0], egui::Label::new(egui::RichText::new(format!("{}", i + 1)).weak().monospace()));
            let lit = has_fx && enabled && self.clip_rack.power;
            let led_fill = if lit { pal.ok } else { pal.button_off };
            let led_fg = if lit { pal.white } else { pal.text_dim };
            if ui
                .add_sized([18.0, 18.0], egui::Button::new(egui::RichText::new(if enabled { "I" } else { "O" }).small().color(led_fg)).fill(led_fill))
                .on_hover_text("Toggle clip effect slot bypass")
                .clicked()
            {
                self.clip_rack.slots[i].enabled = !enabled;
            }
            let shown = current.as_deref().map_or("(empty)", |c| effects::find(c).map_or(c, |e| e.name()));
            let mut pick = None;
            egui::ComboBox::from_id_salt(("mt_clip_slot", i)).selected_text(shown).width(slot_w).show_ui(ui, |ui| {
                if ui.selectable_label(current.is_none(), "(empty)").clicked() {
                    pick = Some(None);
                }
                for e in slot_effects(v1::RELEASE) {
                    if ui.selectable_label(current.as_deref() == Some(e.id()), e.name()).clicked() {
                        pick = Some(Some(e.id().to_string()));
                    }
                }
            });
            match pick {
                Some(None) => {
                    let _ = self.clip_rack.clear_slot(i);
                }
                Some(Some(id)) if current.as_deref() != Some(id.as_str()) => {
                    if let Err(e) = self.clip_rack.set_slot(i, &id, None) {
                        self.note = format!("ERR {e}");
                    }
                }
                _ => {}
            }
            let effect = self.clip_rack.slots[i].effect.as_deref().and_then(effects::find);
            if ui
                .add_enabled(effect.is_some_and(|e| !e.parameters().is_empty()), egui::Button::new("Edit").small())
                .on_hover_text("Edit clip effect parameters")
                .clicked()
            {
                self.actions.push(MtRackAction::EditClipSlot(i));
            }
        });
    }
}
