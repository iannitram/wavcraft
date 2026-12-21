//! Speech Volume Leveler (B038): evens out loud and quiet talkers in one pass.
//!
//! A stateful effect on the [`Run`] seam. The level is the mean power over all active channels
//! (linked, so the stereo image holds) smoothed by a one-pole filter with a 400 ms time constant
//! and corrected for its start-up, which reads as a ~400 ms sliding window. The wanted gain is
//! `amount * (target - level)` in dB, clamped to the cut and boost limits, and the applied gain
//! chases it with an attack (gain falling) and a release (gain rising) time.
//!
//! Below the gate level the gain stops following the level: a cut is held, a boost eases back to
//! 0 dB at the attack rate, so silence and room noise are never raised. There is no lookahead
//! (the seam is length-preserving), so a sudden loud word is caught after the attack time.
//! The sample position is never read from `first_frame`; the run only counts what it has seen.
//!
//! Audition's controls come after the original seven settings: Target Dynamic Range (levels more
//! than that far below the target are background, held like the gate unless Boost Low Signals is
//! on), a Compressor (a 4:1 ratio on the levelled level above its threshold, in dBFS) and a Noise
//! Gate (levels a further Noise Offset below the dynamic range, read over 20 ms, are faded down 60 dB, opening in
//! 10 ms and closing in 100 ms). The dialog shows Audition's controls; the boost and cut limits,
//! the absolute gate level and the attack and release keep their defaults there.

mod run;

use std::io;

use self::run::LevelerRun;
use super::{Effect, ParamDesc, Run, RunContext};

/// Detector time constant, seconds.
pub(super) const DETECTOR_TAU: f64 = 0.4;

/// Indexes of Audition's settings.
pub const DYNAMIC_RANGE: usize = 7;
pub const BOOST_LOW: usize = 8;
pub const COMPRESSOR: usize = 9;
pub const COMP_THRESHOLD: usize = 10;
pub const NOISE_GATE: usize = 11;
pub const GATE_OFFSET: usize = 12;

/// Speech Volume Leveler effect descriptor.
pub struct SpeechLeveler;

impl Effect for SpeechLeveler {
    /// Returns the stable machine identifier (`"speech_leveler"`) for this effect.
    fn id(&self) -> &'static str {
        "speech_leveler"
    }
    /// Returns the display name (`"Speech Volume Leveler"`) shown in the UI.
    fn name(&self) -> &'static str {
        "Speech Volume Leveler"
    }
    /// Returns the 13 parameter descriptors for the leveler, compressor, and noise gate.
    fn parameters(&self) -> &'static [ParamDesc] {
        const P: &[ParamDesc] = &[
            ParamDesc::db("target_db", "Target Volume Level", -40.0, 0.0, -12.0),
            ParamDesc::percent("amount", "Leveling Amount", 0.0, 100.0, 100.0),
            ParamDesc::db("max_gain_db", "Maximum boost", 0.0, 30.0, 12.0),
            ParamDesc::db("max_cut_db", "Maximum cut", 0.0, 30.0, 12.0),
            ParamDesc::db("gate_db", "Gate level", -80.0, -20.0, -80.0),
            ParamDesc::time("attack_ms", "Attack", 10.0, 2000.0, 300.0, "ms"),
            ParamDesc::time("release_ms", "Release", 50.0, 5000.0, 1000.0, "ms"),
            ParamDesc::db("dynamic_range_db", "Target Dynamic Range", 0.0, 100.0, 45.0),
            ParamDesc::choice("boost_low", "Boost Low Signals", &["off", "on"], 0),
            ParamDesc::choice("compressor", "Compressor", &["off", "on"], 0),
            ParamDesc::db("comp_threshold_db", "Threshold", -20.0, 0.0, -6.0),
            ParamDesc::choice("noise_gate", "Noise Gate", &["off", "on"], 0),
            ParamDesc::db("gate_offset_db", "Noise Offset", 0.0, 25.0, 15.0),
        ];
        P
    }
    /// Creates a stateful offline `Run` instance for the Speech Volume Leveler.
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(LevelerRun::new(params, ctx))))
    }
    /// Unsupported stateless entry point; always returns an error directing callers to `begin`.
    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("the Speech Volume Leveler runs through its Run"))
    }
}
