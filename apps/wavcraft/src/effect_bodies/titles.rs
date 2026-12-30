//! Audition dialog titles and minimum parameter-count guards for bespoke effect bodies.

use wavcraft_core::effects::{GEQ_MASTER, notch};

/// Minimum `values.len()` required by each bespoke effect handler before dispatching away from
/// the generic body.
pub(super) fn bespoke_min_len(effect_id: &str) -> Option<usize> {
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

/// The dialog title Audition uses for an effect, where it differs from WavCraft's name.
pub fn audition_title(effect_id: &str, name: &str, values: &[f64]) -> String {
    match effect_id {
        "graphic_eq" => format!("Graphic Equalizer ({} Bands)", [10, 20, 30][values.first().map_or(0, |b| (*b as usize).min(2))]),
        _ => name.to_string(),
    }
}
