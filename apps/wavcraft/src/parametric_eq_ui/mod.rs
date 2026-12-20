//! Custom Audition-style Parametric Equalizer dialog UI: interactive frequency-response graph
//! with draggable L/1-5/H (and HP/LP) nodes, vertical Gain fader (-80..+40 dB), 9-column
//! HP/L/1-5/H/LP parameter matrix, Constant Q/Width, Ultra-Quiet, 30/96 dB range, Presets row,
//! and Power / Preview / Loop / Apply / Close controls.

mod bands;
mod controls;
mod graph;
mod presets;

use egui::{Align2, vec2};
use wavcraft_core::effects::{Effect, peq};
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
            preset_action = presets::draw_presets_row(ui, values, state, preset_name, presets);
            ui.add_space(theme::metrics().space_s);
            ui.separator();
            ui.add_space(theme::metrics().space_s);

            let range_96 = values[peq::RANGE_96] >= 0.5;
            let max_db = if range_96 { 48.0 } else { 15.0 };
            ui.horizontal(|ui| {
                graph::draw_gain_fader(ui, &mut values[peq::MASTER_GAIN]);
                ui.add_space(theme::metrics().space_s);
                graph::draw_response_graph(ui, values, state, max_db);
            });
            ui.add_space(theme::metrics().space_6);

            bands::draw_band_table(ui, values);
            ui.add_space(theme::metrics().space_6);
            ui.separator();
            ui.add_space(theme::metrics().space_s);

            controls::draw_options_row(ui, values);
            ui.add_space(theme::metrics().space_6);
            ui.separator();
            ui.add_space(theme::metrics().space_s);

            answer = controls::draw_footer_row(ui, values, state, preview_on, reset_requested);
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
