//! Presets row for effect dialogs: factory presets, user presets, save, delete, and favourite.

use egui::Ui;
use wavcraft_core::effects::factory_presets::{DEFAULT, factory_presets};
use wavcraft_core::presets::Presets;

use super::{FrameState, SLIDER_W, VALUE_W};
use crate::theme;

/// A preset action for the dialog to carry out on the user's preset folder.
pub enum PresetAction {
    Save,
    Load(String),
    Delete(String),
}

/// The Presets row: factory presets (Audition's names), the user's own below a separator, then
/// save, delete and favourite. Loading a factory preset sets `values` here; a user preset is
/// left to the caller (it reads the file).
pub fn presets_row(
    ui: &mut Ui,
    effect_id: &str,
    values: &mut Vec<f64>,
    state: &mut FrameState,
    preset_name: &mut String,
    presets: Option<&Presets>,
) -> Option<PresetAction> {
    let pal = theme::pal();
    let mut action = None;
    let factory = factory_presets(effect_id);
    let user = presets.and_then(|p| p.list(effect_id).ok()).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Presets:").color(pal.text_dim));
        egui::ComboBox::from_id_salt(("fx-presets", effect_id)).width(SLIDER_W + VALUE_W + 40.0).selected_text(&state.active_preset).show_ui(
            ui,
            |ui| {
                // Audition's three Graphic Equalizer dialogs each list their own presets: show the
                // ones for the band count in use, and keep that count when loading (Default).
                let geq_bands = (effect_id == "graphic_eq").then(|| values.first().copied().unwrap_or(0.0));
                for (name, v) in &factory {
                    if geq_bands.is_some_and(|b| *name != DEFAULT && v.first().copied() != Some(b)) {
                        continue;
                    }
                    if ui.selectable_label(state.active_preset == *name, *name).clicked() {
                        let keep = values.first().copied();
                        *values = v.clone();
                        if let (Some(b), Some(first), Some(_)) = (geq_bands, values.first_mut(), keep) {
                            *first = b;
                        }
                        state.active_preset = (*name).to_string();
                    }
                }
                if !user.is_empty() {
                    ui.separator();
                    for name in &user {
                        if ui.selectable_label(state.active_preset == *name, name).clicked() {
                            state.active_preset = name.clone();
                            action = Some(PresetAction::Load(name.clone()));
                        }
                    }
                }
            },
        );
        if ui.small_button("\u{1F4BE}").on_hover_text("Save Settings as a Preset").clicked() {
            state.save_open = !state.save_open;
        }
        let can_delete = user.iter().any(|u| u == &state.active_preset);
        if ui.add_enabled(can_delete, egui::Button::new("\u{1F5D1}").small()).on_hover_text("Delete Preset").clicked() {
            action = Some(PresetAction::Delete(state.active_preset.clone()));
            state.active_preset = DEFAULT.to_string();
        }
        let star =
            egui::RichText::new(if state.favorite { "\u{2605}" } else { "\u{2606}" }).color(if state.favorite { pal.caution } else { pal.text_dim });
        if ui.add(egui::Button::new(star).small()).on_hover_text("Add to Favorites").clicked() {
            state.favorite = !state.favorite;
        }
    });
    if state.save_open {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Preset name:").color(pal.text_dim));
            ui.add(egui::TextEdit::singleline(preset_name).desired_width(SLIDER_W));
            if ui.small_button("OK").clicked() && !preset_name.trim().is_empty() {
                state.active_preset = preset_name.trim().to_string();
                action = Some(PresetAction::Save);
                state.save_open = false;
            }
            if ui.small_button("Cancel").clicked() {
                state.save_open = false;
            }
        });
    }
    action
}
