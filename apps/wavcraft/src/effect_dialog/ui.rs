use egui::Key;
use wavcraft_core::i18n::tr;
use wavcraft_core::presets::Presets;

use crate::dialog::{Buttons, Dialog, Press, enter_is_free, has_keyboard};
use crate::effect_bodies;
use crate::effect_frame;
use crate::parametric_eq_ui::{self, PeqPresetAction};

use super::controls::control;
use super::state::{Answer, EffectDialog};

impl EffectDialog {
    /// Draw the dialog; `Some` when OK / Enter or Cancel / Escape was chosen. `presets` is the
    /// folder the Presets menu reads and writes (None when there is no config folder).
    pub fn show(&mut self, ctx: &egui::Context, presets: Option<&Presets>) -> Option<Answer> {
        if !self.generator && self.id() == "parametric_eq" {
            let mut reset_req = false;
            let (mut answer, peq_action) = parametric_eq_ui::show(
                ctx,
                &mut self.values,
                &mut self.peq_ui,
                self.preview_on,
                &mut self.preset_name,
                &self.note,
                presets,
                &mut reset_req,
            );
            if reset_req {
                self.reset();
            }
            match peq_action {
                Some(PeqPresetAction::Save) => self.save_preset(presets),
                Some(PeqPresetAction::LoadUser(name)) => self.load_preset(presets, &name),
                Some(PeqPresetAction::DeleteUser(name)) => self.delete_preset(presets, &name),
                None => {}
            }
            if answer.is_none() && !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Enter)) {
                answer = Some(Answer::Ok);
            }
            return answer;
        }
        if !self.generator {
            return self.show_audition(ctx, presets);
        }
        let (title, descs) = (self.name(), self.descs());
        let mut answer = None;
        let cancelled = Dialog::new(title).cancelable(ctx, |ui| {
            egui::Grid::new("effect_params").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                for (desc, value) in descs.iter().zip(self.values.iter_mut()) {
                    ui.label(desc.label);
                    control(ui, desc, value);
                    ui.end_row();
                }
            });
            ui.add_space(crate::theme::metrics().space_6);
            ui.horizontal(|ui| {
                if ui.button(tr("button.reset")).clicked() {
                    self.reset();
                }
                // A Preview button with the keyboard takes Enter for itself.
                let preview = ui.button(tr("button.preview"));
                let mut previewing = has_keyboard(ui, preview.id);
                if preview.clicked() {
                    answer = Some(Answer::Preview);
                }
                if self.offers_preview() {
                    let toggle = ui.button(tr(if self.preview_on { "button.stop_preview" } else { "button.preview" }));
                    previewing |= has_keyboard(ui, toggle.id);
                    if toggle.clicked() {
                        answer = Some(Answer::TogglePreview);
                    }
                }
                // Otherwise Enter means OK here, whatever else has the keyboard.
                match Buttons::ok_cancel().enter(!previewing).end(ui) {
                    Some(Press::Confirm) => answer = Some(Answer::Ok),
                    Some(_) => answer = Some(Answer::Cancel),
                    None => {}
                }
            });
            if !self.note.is_empty() {
                ui.label(&self.note);
            }
        });
        if answer.is_none() {
            if ctx.input(|i| i.key_pressed(Key::Enter)) {
                answer = Some(Answer::Ok);
            } else if cancelled {
                answer = Some(Answer::Cancel);
            }
        }
        answer
    }

    /// Every effect but the Parametric Equalizer: Audition's frame around the effect's body.
    fn show_audition(&mut self, ctx: &egui::Context, presets: Option<&Presets>) -> Option<Answer> {
        let id = self.id();
        let normalize = id == "normalize";
        let title =
            if normalize { "Normalize".to_string() } else { format!("Effect - {}", effect_bodies::audition_title(id, self.name(), &self.values)) };
        let descs = self.descs();
        let offers_preview = self.offers_preview();
        let mut answer = None;
        let mut preset_action = None;
        let dialog = Dialog::new(title).id(egui::Id::new(("effect-dialog", id)));
        let cancelled = dialog.cancelable(ctx, |ui| {
            if normalize {
                effect_bodies::normalize(ui, &mut self.values);
                ui.add_space(crate::theme::metrics().space_6);
                // Enter means Apply unless another widget takes it.
                let enter = enter_is_free(ui.ctx());
                let row = Buttons::default().confirm(tr("button.apply")).cancel(tr("button.close"));
                match row.enter(enter).answer(ui) {
                    Some(true) => answer = Some(Answer::Ok),
                    Some(false) => answer = Some(Answer::Cancel),
                    None => {}
                }
                return;
            }
            preset_action = effect_frame::presets_row(ui, id, &mut self.values, &mut self.frame, &mut self.preset_name, presets);
            ui.separator();
            effect_bodies::body(ui, id, descs, &mut self.values, &mut self.body, self.io_channels);
            if id == "noise_reduction" {
                let print = wavcraft_core::noise::current();
                if crate::noise_reduction_ui::section(ui, &self.values, print.as_deref()) {
                    answer = Some(Answer::SelectEntireFile);
                }
            }
            if let Some(a) = effect_frame::footer(ui, &mut self.frame, self.io_channels, offers_preview, self.preview_on) {
                answer = Some(a);
            }
            if !self.note.is_empty() {
                ui.label(egui::RichText::new(&self.note).small());
            }
        });
        match preset_action {
            Some(effect_frame::PresetAction::Save) => self.save_preset(presets),
            Some(effect_frame::PresetAction::Load(name)) => self.load_preset(presets, &name),
            Some(effect_frame::PresetAction::Delete(name)) => self.delete_preset(presets, &name),
            None => {}
        }
        if cancelled && answer.is_none() {
            answer = Some(Answer::Cancel);
        }
        if answer.is_none() && !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Enter)) {
            answer = Some(Answer::Ok);
        }
        answer
    }
}
