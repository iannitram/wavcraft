use egui::{Align2, Key, vec2};
use wavcraft_core::presets::Presets;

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
            if answer.is_none() && !ctx.egui_wants_keyboard_input() {
                if ctx.input(|i| i.key_pressed(Key::Enter)) {
                    answer = Some(Answer::Ok);
                } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    answer = Some(Answer::Cancel);
                }
            }
            return answer;
        }
        if !self.generator {
            return self.show_audition(ctx, presets);
        }
        let (title, descs) = (self.name(), self.descs());
        let mut answer = None;
        // Opens in the middle and can be dragged off the selection (an anchored window cannot).
        let window = egui::Window::new(title).pivot(Align2::CENTER_CENTER).default_pos(ctx.content_rect().center());
        window.collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("effect_params").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                for (desc, value) in descs.iter().zip(self.values.iter_mut()) {
                    ui.label(desc.label);
                    control(ui, desc, value);
                    ui.end_row();
                }
            });
            ui.add_space(crate::theme::metrics().space_6);
            ui.horizontal(|ui| {
                if ui.button("OK").clicked() {
                    answer = Some(Answer::Ok);
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(Answer::Cancel);
                }
                if ui.button("Reset").clicked() {
                    self.reset();
                }
                if ui.button("Preview").clicked() {
                    answer = Some(Answer::Preview);
                }
                if self.offers_preview() && ui.button(if self.preview_on { "Stop Preview" } else { "Preview" }).clicked() {
                    answer = Some(Answer::TogglePreview);
                }
            });
            if !self.note.is_empty() {
                ui.label(&self.note);
            }
        });
        if answer.is_none() {
            if ctx.input(|i| i.key_pressed(Key::Enter)) {
                answer = Some(Answer::Ok);
            } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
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
        let mut open = true;
        egui::Window::new(title)
            .id(egui::Id::new(("effect-dialog", id)))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                if normalize {
                    let m = crate::theme::metrics();
                    let btn_w = effect_frame::VALUE_W + m.space_l;
                    effect_bodies::normalize(ui, &mut self.values);
                    ui.add_space(m.space_6);
                    // In a row of their own: straight in the window the layout takes all its height.
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new("Close").min_size(vec2(btn_w, 0.0))).clicked() {
                                answer = Some(Answer::Cancel);
                            }
                            if ui.add(egui::Button::new("Apply").min_size(vec2(btn_w, 0.0))).clicked() {
                                answer = Some(Answer::Ok);
                            }
                        });
                    });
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
        if !open && answer.is_none() {
            answer = Some(Answer::Cancel);
        }
        if answer.is_none() && !ctx.egui_wants_keyboard_input() {
            if ctx.input(|i| i.key_pressed(Key::Enter)) {
                answer = Some(Answer::Ok);
            } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
                answer = Some(Answer::Cancel);
            }
        }
        answer
    }
}
