//! Reference `Invert` effect and the global effect registry (`REGISTRY`, `all`, `listed`, `find`).

use std::io;

use super::{
    Amplify, ChannelMixer, DcOffset, DeEsser, DeHummer, DeReverb, Delay, Effect, FadeIn, FadeOut, FftFilter, Gain, GraphicEq, HighPass, LowPass,
    NoiseReduction, Normalize, Notch, ParametricEq, PhaseCorrection, PitchShift, Plate, Reverb, Saturator, SpeechLeveler, TimeShift, analog_delay,
    center_channel, chorus_flanger, compressors, distortion, dynamics, echo, graphic_phase_shifter, guitar_suite, mastering, modulation,
    scientific_filter, stereo_expander, studio_reverb, vocal_enhancer,
};

/// Polarity inversion: every sample times -1. The reference effect.
pub struct Invert;

impl Effect for Invert {
    fn id(&self) -> &'static str {
        "invert"
    }
    fn name(&self) -> &'static str {
        "Invert"
    }
    fn process(&self, _params: &[f64], _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        for (i, o) in input.iter().zip(output.iter_mut()) {
            for (a, b) in i.iter().zip(o.iter_mut()) {
                *b = -*a;
            }
        }
        Ok(())
    }
}

/// Every effect, in Effects-menu order.
pub static REGISTRY: &[&dyn Effect] = &[
    &Invert,
    &Gain,
    &ParametricEq,
    &HighPass,
    &LowPass,
    &Notch,
    &DcOffset,
    &dynamics::Dynamics,
    &DeEsser,
    &Reverb,
    &Delay,
    &Plate,
    &PitchShift,
    &Saturator,
    &FadeIn,
    &FadeOut,
    &NoiseReduction,
    &FftFilter,
    &DeReverb,
    &PhaseCorrection,
    &DeHummer,
    &ChannelMixer,
    &GraphicEq,
    &SpeechLeveler,
    &TimeShift,
    &Normalize,
    &Amplify,
    &echo::Echo,
    &analog_delay::AnalogDelay,
    &modulation::Chorus,
    &modulation::Flanger,
    &modulation::Phaser,
    &guitar_suite::GuitarSuite,
    &chorus_flanger::ChorusFlanger,
    &compressors::HardLimiter,
    &compressors::SingleBandCompressor,
    &compressors::TubeCompressor,
    &compressors::MultibandCompressor,
    &compressors::DynamicsProcessing,
    &scientific_filter::ScientificFilter,
    &stereo_expander::StereoExpander,
    &graphic_phase_shifter::GraphicPhaseShifter,
    &distortion::Distortion,
    &vocal_enhancer::VocalEnhancer,
    &center_channel::CenterChannel,
    &mastering::Mastering,
    &studio_reverb::StudioReverb,
];

/// Every registered effect.
pub fn all() -> &'static [&'static dyn Effect] {
    REGISTRY
}

/// Effects v1 rules out (docs/v1/v1.md, "Deliberately not in v1"). A release build does not
/// list them; their code and their registry places stay.
pub const OUT_OF_V1: &[&str] = &[
    "dehummer",
    "dereverb",
    // Audition-parity effects added after the v1 scope was set: v1's Dynamics covers the
    // compressor and limiter (owner's ruling 5, 2026-10-26), and docs/v1/v1.md puts the Hard
    // Limiter after v1.
    "hard_limiter",
    "single_band_compressor",
    "tube_compressor",
    "multiband_compressor",
    "dynamics_processing",
    "scientific_filter",
    "stereo_expander",
    "graphic_phase_shifter",
    // Reapplied with these, and held back until after 1.0 the same way (owner ruling, 2026-12-14).
    "guitar_suite",
    "chorus_flanger",
    "distortion",
    "vocal_enhancer",
    "center_channel",
    "mastering",
    "studio_reverb",
];

/// The effects a release build (`release`) or a debug build lists, with their [`all`] indexes
/// unchanged: a release build leaves out the ids in [`OUT_OF_V1`].
pub fn listed(release: bool) -> impl Iterator<Item = (usize, &'static dyn Effect)> {
    REGISTRY.iter().copied().enumerate().filter(move |(_, e)| !(release && OUT_OF_V1.contains(&e.id())))
}

/// The effect with this [`Effect::id`].
pub fn find(id: &str) -> Option<&'static dyn Effect> {
    REGISTRY.iter().copied().find(|e| e.id() == id)
}
