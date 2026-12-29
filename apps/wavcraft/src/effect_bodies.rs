//! The bodies of the effect dialogs, each laid out after the matching Audition 2025 dialog
//! (recorded 2026-12-09): Amplify, Analog Delay, Center Channel Extractor, Channel Mixer, Chorus, Chorus/Flanger, DeEsser, DeHummer,
//! Delay, Distortion, Dynamics, Dynamics Processing, Echo, FFT Filter, Flanger, Graphic Equalizer, Guitar Suite, Hard
//! Limiter, Mastering, Multiband Compressor, Notch Filter, Phaser, Pitch Shifter, Scientific Filter,
//! Single-band Compressor, Speech Volume Leveler, Stereo Expander, Studio Reverb, Tube-modeled Compressor,
//! Vocal Enhancer and Normalize, plus an Audition-styled body for every other effect (dim right-aligned labels,
//! tick-labelled sliders, blue values). The frame around them is [`crate::effect_frame`].
//!
//! Controls Audition has and WavCraft's effect does not are left out (the Pitch Shifter's precision
//! and splicing); the DeEsser's live gain-reduction meter is drawn greyed out.

use egui::Ui;
use wavcraft_core::effects::{GEQ_MASTER, ParamDesc, notch};

use crate::effect_frame::SLIDER_W;

mod amplify_norm;
mod center_channel;
mod compressors;
mod curve_edit;
mod deesser_leveler;
mod dehummer;
mod delay_echo;
mod distortion;
mod dynamics;
mod dynamics_proc;
mod eq_notch;
mod fft_filter;
mod generic;
mod guitar_pitch;
mod mastering;
mod modulation;
mod stereo_phase_sci;
mod studio_reverb;
mod vocal_enhancer;
mod widgets;

#[cfg(test)]
mod tests;

pub use amplify_norm::normalize;
#[allow(unused_imports)]
pub use generic::nice_ticks;

/// Width of the label column in most bodies.
const LABEL_W: f32 = 118.0;
/// Height of the DeEsser's spectrum graph, and the Graphic Equalizer's band sliders.
const GRAPH_H: f32 = 200.0;
const BAND_H: f32 = 150.0;
/// Indent of the check boxes and radio buttons under a column of slider rows.
const CHECK_INDENT: f32 = 158.0;
/// Room around Dynamics Processing's transfer graph for its scale.
const TRANSFER_MARGIN: f32 = 30.0;
/// Side of Dynamics Processing's transfer graph.
const TRANSFER_SIDE: f32 = 260.0;
/// Width of each word under the Stereo Expander sliders (Left, Center, Right): a third of a slider.
const SCALE_WORD_W: f32 = SLIDER_W / 3.0;

/// What a body keeps while its dialog is open.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BodyState {
    /// Channel Mixer: the output channel tab (0 L, 1 R).
    pub mixer_tab: usize,
    /// Dynamics Processing: the tab (0 Dynamics, 1 Settings).
    pub dynproc_tab: usize,
    /// Distortion: the Positive and Negative curves change together.
    pub distortion_linked: bool,
    /// Center Channel Extractor: the tab (0 Extraction, 1 Discrimination).
    pub center_tab: usize,
}

/// Minimum `values.len()` required by each bespoke effect handler before dispatching away from
/// the generic body.
fn bespoke_min_len(effect_id: &str) -> Option<usize> {
    Some(match effect_id {
        "amplify" => 3,
        "channel_mixer" => 4,
        "deesser" => 6,
        "dehummer" => wavcraft_core::effects::dehummer::HUM_ONLY + 1,
        "graphic_eq" => GEQ_MASTER + 1,
        "pitch_shift" => 2,
        "notch" => notch::FIX_GAIN_DB + 1,
        "delay" => 6,
        "speech_leveler" => wavcraft_core::effects::speech_leveler::GATE_OFFSET + 1,
        "dynamics" => wavcraft_core::effects::dynamics::LIMIT_RELEASE + 1,
        "echo" => wavcraft_core::effects::echo::BOUNCE + 1,
        "analog_delay" => wavcraft_core::effects::analog_delay::SPREAD + 1,
        "chorus" => wavcraft_core::effects::modulation::chorus::WET + 1,
        "flanger" => wavcraft_core::effects::modulation::flanger::MIX + 1,
        "phaser" => wavcraft_core::effects::modulation::phaser::GAIN + 1,
        "guitar_suite" => wavcraft_core::effects::guitar_suite::MIX + 1,
        "chorus_flanger" => wavcraft_core::effects::chorus_flanger::TRANSIENCE + 1,
        "hard_limiter" => wavcraft_core::effects::compressors::limiter::LINK + 1,
        "single_band_compressor" | "tube_compressor" => wavcraft_core::effects::compressors::comp::GAIN + 1,
        "multiband_compressor" => wavcraft_core::effects::compressors::multiband::LINK_BANDS + 1,
        "dynamics_processing" => wavcraft_core::effects::compressors::dynproc::HIGH_CUT + 1,
        "stereo_expander" => wavcraft_core::effects::stereo_expander::EXPAND + 1,
        "graphic_phase_shifter" => {
            wavcraft_core::effects::graphic_phase_shifter::POINTS + 2 * wavcraft_core::effects::graphic_phase_shifter::MAX_POINTS
        }
        "fft_filter" => wavcraft_core::effects::fft_filter::POINTS + 2 * wavcraft_core::effects::fft_filter::MAX_POINTS,
        "center_channel" => wavcraft_core::effects::center_channel::WINDOW_WIDTH + 1,
        "distortion" => wavcraft_core::effects::distortion::POINTS[1] + 2 * wavcraft_core::effects::distortion::MAX_POINTS,
        "scientific_filter" => wavcraft_core::effects::scientific_filter::HIGH_WIDTH + 1,
        "vocal_enhancer" => wavcraft_core::effects::vocal_enhancer::MODE + 1,
        "mastering" => wavcraft_core::effects::mastering::OUTPUT_GAIN_DB + 1,
        "studio_reverb" => wavcraft_core::effects::studio_reverb::WET + 1,
        _ => return None,
    })
}

/// Draw the body for `effect_id`: a custom one where Audition's layout is known and `values`
/// holds enough parameters for that layout, else the Audition-styled generic one.
pub fn body(ui: &mut Ui, effect_id: &str, descs: &[ParamDesc], values: &mut [f64], state: &mut BodyState, channels: usize) {
    if bespoke_min_len(effect_id).is_some_and(|required_len| values.len() < required_len) {
        generic::generic(ui, descs, values);
        return;
    }
    match effect_id {
        "amplify" => amplify_norm::amplify(ui, values, channels),
        "channel_mixer" => amplify_norm::channel_mixer(ui, values, state),
        "deesser" => deesser_leveler::deesser(ui, values),
        "dehummer" => dehummer::dehummer(ui, values),
        "graphic_eq" => eq_notch::graphic_eq(ui, values),
        "pitch_shift" => guitar_pitch::pitch_shift(ui, values),
        "notch" => eq_notch::notch_filter(ui, values),
        "delay" => delay_echo::delay(ui, values),
        "speech_leveler" => deesser_leveler::speech_leveler(ui, values),
        "dynamics" => dynamics::dynamics(ui, values),
        "echo" => delay_echo::echo(ui, values),
        "analog_delay" => delay_echo::analog_delay(ui, values),
        "chorus" => modulation::chorus(ui, values),
        "flanger" => modulation::flanger(ui, values),
        "phaser" => modulation::phaser(ui, values),
        "guitar_suite" => guitar_pitch::guitar_suite(ui, values),
        "chorus_flanger" => modulation::chorus_flanger(ui, values),
        "hard_limiter" => compressors::hard_limiter(ui, values),
        "single_band_compressor" => compressors::single_band_compressor(ui, values),
        "tube_compressor" => compressors::tube_compressor(ui, values),
        "multiband_compressor" => compressors::multiband_compressor(ui, values),
        "dynamics_processing" => dynamics_proc::dynamics_processing(ui, values, state),
        "stereo_expander" => stereo_phase_sci::stereo_expander(ui, values),
        "graphic_phase_shifter" => stereo_phase_sci::graphic_phase_shifter(ui, values),
        "fft_filter" => fft_filter::fft_filter(ui, values),
        "center_channel" => center_channel::center_channel(ui, values, state),
        "distortion" => distortion::distortion(ui, values, state),
        "scientific_filter" => stereo_phase_sci::scientific_filter(ui, values),
        "vocal_enhancer" => vocal_enhancer::vocal_enhancer(ui, values),
        "mastering" => mastering::mastering(ui, values),
        "studio_reverb" => studio_reverb::studio_reverb(ui, values),
        _ => generic::generic(ui, descs, values),
    }
}

/// The dialog title Audition uses for an effect, where it differs from WavCraft's name.
pub fn audition_title(effect_id: &str, name: &str, values: &[f64]) -> String {
    match effect_id {
        "graphic_eq" => format!("Graphic Equalizer ({} Bands)", [10, 20, 30][values.first().map_or(0, |b| (*b as usize).min(2))]),
        _ => name.to_string(),
    }
}
