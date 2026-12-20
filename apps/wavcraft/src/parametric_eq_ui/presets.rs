//! Presets selector row, Save/Del buttons, favorite toggle, and save name popup for the Parametric EQ dialog.

use wavcraft_core::effects::parametric_eq_factory_presets;
use wavcraft_core::presets::Presets;

use crate::theme;

use super::{PeqPresetAction, PeqUiState};

/// Draws the top presets selector row with Save, Del, favorite toggle, and inline save name popup.
pub(super) fn draw_presets_row(
    ui: &mut egui::Ui,
    values: &mut Vec<f64>,
    state: &mut PeqUiState,
    preset_name: &mut String,
    presets: Option<&Presets>,
) -> Option<PeqPresetAction> {
    let pal = theme::pal();
    let mut preset_action = None;
    let user_presets = presets.and_then(|p| p.list("parametric_eq").ok()).unwrap_or_default();
    let factory = parametric_eq_factory_presets();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Presets:").color(pal.text_dim));
        egui::ComboBox::from_id_salt("peq-presets").width(240.0).selected_text(&state.active_preset).show_ui(ui, |ui| {
            for (fname, fvals) in &factory {
                if ui.selectable_label(state.active_preset == *fname, *fname).clicked() {
                    *values = fvals.clone();
                    state.active_preset = (*fname).to_string();
                }
            }
            if !user_presets.is_empty() {
                ui.separator();
                for uname in &user_presets {
                    if ui.selectable_label(state.active_preset == *uname, uname).clicked() {
                        state.active_preset = uname.clone();
                        preset_action = Some(PeqPresetAction::LoadUser(uname.clone()));
                    }
                }
            }
        });
        if ui.small_button("Save").on_hover_text("Save current EQ settings as a preset").clicked() {
            state.save_popup = !state.save_popup;
            if preset_name.is_empty() && state.active_preset != "(Default)" {
                *preset_name = state.active_preset.clone();
            }
        }
        let can_delete = user_presets.iter().any(|u| u == &state.active_preset);
        if ui.add_enabled(can_delete, egui::Button::new("Del").small()).on_hover_text("Delete selected user preset").clicked() {
            preset_action = Some(PeqPresetAction::DeleteUser(state.active_preset.clone()));
            state.active_preset = "(Default)".to_string();
        }
        let star_col = if state.favorite { pal.caution } else { pal.text_dim };
        if ui
            .add(egui::Button::new(egui::RichText::new(if state.favorite { "\u{2605}" } else { "\u{2606}" }).color(star_col)).small())
            .on_hover_text("Mark preset as favorite")
            .clicked()
        {
            state.favorite = !state.favorite;
        }
        if state.save_popup {
            ui.add(egui::TextEdit::singleline(preset_name).desired_width(theme::metrics().eq_preset_name_width).hint_text("Preset name"));
            if ui.small_button("OK").clicked() && !preset_name.trim().is_empty() {
                state.active_preset = preset_name.trim().to_string();
                preset_action = Some(PeqPresetAction::Save);
                state.save_popup = false;
            }
        }
    });
    preset_action
}
