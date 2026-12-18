//! Custom Audition-style Parametric Equalizer dialog UI: interactive frequency-response graph
//! with draggable L/1-5/H (and HP/LP) nodes, vertical Gain fader (-80..+40 dB), 9-column
//! HP/L/1-5/H/LP parameter matrix, Constant Q/Width, Ultra-Quiet, 30/96 dB range, Presets row,
//! and Power / Preview / Loop / Apply / Close controls.

mod bands;
mod graph;

use egui::{Align2, vec2};
use wavcraft_core::effects::{Effect, parametric_eq_factory_presets, peq};
use wavcraft_core::presets::Presets;

use crate::effect_dialog::Answer;
use crate::theme;

const MIN_HZ: f64 = 20.0;
const MAX_HZ: f64 = 20_000.0;
const GRAPH_H: f32 = 236.0;

/// Persistent UI-only state kept on an open Parametric Equalizer dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct PeqUiState {
    pub active_preset: String,
    pub favorite: bool,
    pub loop_preview: bool,
    pub dragging_node: Option<usize>,
    pub save_popup: bool,
}

impl Default for PeqUiState {
    /// Initializes dialog UI state with the "(Default)" preset, loop preview enabled, and no active drag or save popup.
    fn default() -> Self {
        Self { active_preset: "(Default)".to_string(), favorite: false, loop_preview: true, dragging_node: None, save_popup: false }
    }
}

/// Action requested on the dialog's preset store.
pub enum PeqPresetAction {
    Save,
    LoadUser(String),
    DeleteUser(String),
}

struct BandSpec {
    label: &'static str,
    freq_idx: usize,
    gain_idx: usize,
    q_idx: Option<usize>,
    mask_bit: u32,
}

const GRAPH_BANDS: [BandSpec; 7] = [
    BandSpec { label: "L", freq_idx: peq::LOW_FREQ, gain_idx: peq::LOW_GAIN, q_idx: None, mask_bit: peq::BIT_LOW },
    BandSpec { label: "1", freq_idx: peq::B1_FREQ, gain_idx: peq::B1_GAIN, q_idx: Some(peq::B1_Q), mask_bit: peq::BIT_B1 },
    BandSpec { label: "2", freq_idx: peq::B2_FREQ, gain_idx: peq::B2_GAIN, q_idx: Some(peq::B2_Q), mask_bit: peq::BIT_B2 },
    BandSpec { label: "3", freq_idx: peq::B3_FREQ, gain_idx: peq::B3_GAIN, q_idx: Some(peq::B3_Q), mask_bit: peq::BIT_B3 },
    BandSpec { label: "4", freq_idx: peq::B4_FREQ, gain_idx: peq::B4_GAIN, q_idx: Some(peq::B4_Q), mask_bit: peq::BIT_B4 },
    BandSpec { label: "5", freq_idx: peq::B5_FREQ, gain_idx: peq::B5_GAIN, q_idx: Some(peq::B5_Q), mask_bit: peq::BIT_B5 },
    BandSpec { label: "H", freq_idx: peq::HIGH_FREQ, gain_idx: peq::HIGH_GAIN, q_idx: None, mask_bit: peq::BIT_HIGH },
];

/// Decodes the active-band bitmask from the flat f64 parameter array, defaulting to all bands enabled.
fn band_mask(values: &[f64]) -> u32 {
    values.get(peq::BAND_MASK).copied().unwrap_or(f64::from(peq::ALL_BANDS)).round() as u32
}

/// Draw the full Parametric Equalizer window content.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ctx: &egui::Context,
    values: &mut Vec<f64>,
    state: &mut PeqUiState,
    preview_on: bool,
    preset_name: &mut String,
    note: &str,
    presets: Option<&Presets>,
    reset_requested: &mut bool,
) -> (Option<Answer>, Option<PeqPresetAction>) {
    if values.len() < peq::COUNT {
        let defaults: Vec<f64> = wavcraft_core::effects::ParametricEq.parameters().iter().map(|d| d.default).collect();
        while values.len() < defaults.len() {
            values.push(defaults[values.len()]);
        }
    }
    let mut answer = None;
    let mut preset_action = None;
    let mut open = true;
    egui::Window::new("Effect - Parametric Equalizer")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let pal = theme::pal();
            // 1. Top Presets row: dropdown + Save + Delete + Favorite star.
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
            ui.add_space(theme::metrics().space_s);
            ui.separator();
            ui.add_space(theme::metrics().space_s);

            // 2. Main row: Left vertical Master Gain fader + Center frequency-response graph.
            let range_96 = values[peq::RANGE_96] >= 0.5;
            let max_db = if range_96 { 48.0 } else { 15.0 };
            ui.horizontal(|ui| {
                graph::draw_gain_fader(ui, &mut values[peq::MASTER_GAIN]);
                ui.add_space(theme::metrics().space_s);
                graph::draw_response_graph(ui, values, state, max_db);
            });
            ui.add_space(theme::metrics().space_6);

            // 3. Per-band 9-column control matrix (HP | L | 1 | 2 | 3 | 4 | 5 | H | LP).
            bands::draw_band_table(ui, values);
            ui.add_space(theme::metrics().space_6);
            ui.separator();
            ui.add_space(theme::metrics().space_s);

            // 4. Options row: Constant Q / Width | Ultra-Quiet | Range 30 dB / 96 dB.
            ui.horizontal(|ui| {
                ui.add_space(theme::metrics().eq_gain_gap);
                ui.label(egui::RichText::new("Constant:").color(pal.text_dim));
                let mut const_w = values[peq::CONSTANT_WIDTH] >= 0.5;
                if ui.radio(!const_w, "Q").clicked() {
                    const_w = false;
                }
                if ui.radio(const_w, "Width").clicked() {
                    const_w = true;
                }
                values[peq::CONSTANT_WIDTH] = if const_w { 1.0 } else { 0.0 };

                ui.add_space(theme::metrics().space_16);
                let mut uq = values[peq::ULTRA_QUIET] >= 0.5;
                if ui.checkbox(&mut uq, "Ultra-Quiet").on_hover_text("Use 64-bit floating-point filter precision").changed() {
                    values[peq::ULTRA_QUIET] = if uq { 1.0 } else { 0.0 };
                }

                ui.add_space(theme::metrics().space_16);
                ui.label(egui::RichText::new("Range:").color(pal.text_dim));
                let mut r96 = values[peq::RANGE_96] >= 0.5;
                if ui.radio(!r96, "30 dB").clicked() {
                    r96 = false;
                }
                if ui.radio(r96, "96 dB").clicked() {
                    r96 = true;
                }
                values[peq::RANGE_96] = if r96 { 1.0 } else { 0.0 };
            });

            ui.add_space(theme::metrics().space_6);
            ui.separator();
            ui.add_space(theme::metrics().space_s);

            // 5. Footer: In/Out info + Power, Preview, Loop, Reset, Apply, Close.
            ui.label(egui::RichText::new("In: L, R | Out: L, R").small().color(pal.text_dim));
            ui.add_space(theme::metrics().space_xs);
            ui.horizontal(|ui| {
                let power_on = values[peq::POWER] >= 0.5;
                let pwr_fill = if power_on { pal.ok } else { pal.button_off };
                let pwr_fg = if power_on { pal.white } else { pal.text_dim };
                if ui
                    .add_sized([28.0, 22.0], egui::Button::new(egui::RichText::new("I/O").small().color(pwr_fg)).fill(pwr_fill))
                    .on_hover_text("Toggle effect power (bypass)")
                    .clicked()
                {
                    values[peq::POWER] = if power_on { 0.0 } else { 1.0 };
                }
                let play_fill = if preview_on { pal.accent } else { pal.button_off };
                let play_fg = if preview_on { pal.white } else { pal.text };
                if ui
                    .add_sized(
                        [28.0, 22.0],
                        egui::Button::new(egui::RichText::new(if preview_on { "\u{25A0}" } else { "\u{25B6}" }).color(play_fg)).fill(play_fill),
                    )
                    .on_hover_text(if preview_on { "Stop live preview" } else { "Preview effect live" })
                    .clicked()
                {
                    answer = Some(Answer::TogglePreview);
                }
                let loop_fill = if state.loop_preview { pal.well } else { pal.button_off };
                let loop_fg = if state.loop_preview { pal.accent } else { pal.text_dim };
                if ui
                    .add_sized([42.0, 22.0], egui::Button::new(egui::RichText::new("Loop").small().color(loop_fg)).fill(loop_fill))
                    .on_hover_text("Loop live preview")
                    .clicked()
                {
                    state.loop_preview = !state.loop_preview;
                }
                if ui.button("Reset").clicked() {
                    *reset_requested = true;
                    state.active_preset = "(Default)".to_string();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new("Close").min_size(vec2(theme::metrics().eq_button_width, theme::metrics().eq_button_height)))
                        .clicked()
                    {
                        answer = Some(Answer::Cancel);
                    }
                    if ui
                        .add(egui::Button::new("Apply").min_size(vec2(theme::metrics().eq_button_width, theme::metrics().eq_button_height)))
                        .clicked()
                    {
                        answer = Some(Answer::Ok);
                    }
                });
            });
            if !note.is_empty() {
                ui.add_space(theme::metrics().space_xs);
                ui.label(egui::RichText::new(note).small().color(pal.text_dim));
            }
        });

    if !open && answer.is_none() {
        answer = Some(Answer::Cancel);
    }
    (answer, preset_action)
}
