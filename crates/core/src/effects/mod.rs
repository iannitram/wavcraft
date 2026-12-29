//! The effect seam (f01): an [`Effect`] is a named, parameterised sample processor. [`apply`]
//! runs one over a range of a [`DocState`](crate::doc::DocState) through the streamed
//! [`replace_range`](crate::doc::edit::replace_range) path (64 K-frame chunks, so a file is never
//! held in RAM), labelled with the effect's name for the undo step. The registry ([`all`],
//! [`find`]) feeds the action table (`effect.<id>`, see [`crate::actions::all_actions`]) and the
//! app's Effects menu.
//!
//! To add an effect: write a type implementing [`Effect`] in its own file, and add it to
//! [`REGISTRY`]. Nothing else changes.

mod amplify;
pub mod analog_delay;
#[cfg(test)]
mod card129_tests;
pub mod center_channel;
mod channel_mixer;
pub mod chorus_flanger;
mod compare;
pub mod compressors;
mod deesser;
pub mod dehummer;
pub mod delay;
mod dereverb;
pub mod distortion;
mod dsp_run;
pub mod dynamics;
pub mod dynamics_graph;
pub mod echo;
mod eq;
pub mod factory_presets;
pub mod fade;
pub mod fft_filter;
mod gain;
mod graphic_eq;
pub mod graphic_phase_shifter;
pub mod guitar_suite;
pub mod mastering;
pub mod modulation;
mod noise_reduction;
mod normalize;
pub mod oneshot;
mod params;
mod phase_correction;
pub mod pitch_presets;
mod pitch_saturate;
mod plate;
pub mod preview;
mod registry;
mod reverb;
mod reverse;
pub mod scientific_filter;
mod seam;
pub mod speech_leveler;
pub mod stereo_expander;
mod stream;
pub mod studio_reverb;
mod time_shift;
pub mod vocal_enhancer;

pub use channel_mixer::ChannelMixer;
pub use compare::{AbCompare, Side};
pub use oneshot::{EffectParams, FadeCurve, FadeDir, MAX_GAIN_DB, amplify, amplify_guarded, fade, fade_label, headroom_db, normalize, peak, reverse};
// E2 (issue #28). The amplify module's own MAX_GAIN_DB (+40 dB, f64) is aliased because
// oneshot::MAX_GAIN_DB (+96 dB, f32) already owns that name here.
pub use amplify::{Amplify, DEFAULT_GAIN_DB, MAX_GAIN_DB as AMPLIFY_MAX_GAIN_DB, MIN_GAIN_DB, amplify_gains, db_to_linear};
pub use deesser::DeEsser;
pub use dehummer::DeHummer;
pub use delay::Delay;
pub use dereverb::DeReverb;
pub use eq::{
    DcOffset, HighPass, LowPass, Notch, PEQ_PASS_SLOPES, ParametricEq, notch, notch_coeffs, notch_response_db, parametric_coeffs,
    parametric_eq_factory_presets, parametric_eq_response_db, peq,
};
pub use fade::{FadeIn, FadeOut};
pub use fft_filter::FftFilter;
pub use gain::Gain;
pub use graphic_eq::{CENTRES_10, CENTRES_20, CENTRES_30, GraphicEq, MASTER as GEQ_MASTER, RANGE as GEQ_RANGE, SHELF_HZ as GEQ_SHELF_HZ};
pub use noise_reduction::{NoiseReduction, threshold_curve_db};
pub use normalize::{Normalize, normalize_gains, target_peak};
pub use params::{ParamDesc, ParamKind, Params, describe, describe_list, parse_list, parse_params, validate, validate_list};
pub use phase_correction::{PhaseCorrection, measure_lag};
pub use pitch_saturate::{PitchShift, Saturator};
pub use plate::Plate;
pub use registry::{Invert, OUT_OF_V1, REGISTRY, all, find, listed};
pub use reverb::Reverb;
pub use reverse::{mirror_range, reverse_frames};
pub(crate) use seam::CHUNK_HINT;
pub use seam::{Effect, Run, RunContext, apply};
pub use speech_leveler::SpeechLeveler;
pub use stream::{EffectStream, NO_STREAM, can_stream, open_stream};
pub use time_shift::TimeShift;
