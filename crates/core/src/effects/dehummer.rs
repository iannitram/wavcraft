//! Audition-style DeHummer (B073): remove mains hum (or any fundamental in 20..20000 Hz) and
//! up to 8 harmonics with per-harmonic linear dB slope taper and resonant Output Hum Only
//! audition.
//!
//! Uses `f64` transposed Direct Form II RBJ biquads shared across offline `Effect::begin` and
//! live Effects Rack `Effect::stream`, with zero audio-thread allocations and deterministic
//! `reset()`. Harmonics at or above `0.45 * sample_rate` are skipped cleanly.

mod biquad;
mod runner;

use std::io;

use self::runner::HumRun;
pub use self::runner::{harmonic_gain_db, response_db};
use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

/// Parameter index for the fundamental hum frequency in Hz.
pub const FREQUENCY: usize = 0;
/// Parameter index for the notch/bandpass Q factor.
pub const Q: usize = 1;
/// Parameter index for the fundamental notch gain in dB.
pub const GAIN_DB: usize = 2;
/// Parameter index for the number of harmonics (`1..=8`).
pub const HARMONICS: usize = 3;
/// Parameter index for the harmonic slope taper percentage.
pub const SLOPE: usize = 4;
/// Parameter index for Output Hum Only audition toggle.
pub const HUM_ONLY: usize = 5;

/// Labels for the Output Hum Only toggle parameter.
const OFF_ON: &[&str] = &["Off", "On"];

/// Audition-style harmonic hum remover effect.
pub struct DeHummer;

impl Effect for DeHummer {
    fn id(&self) -> &'static str {
        "dehummer"
    }
    fn name(&self) -> &'static str {
        "DeHummer"
    }
    fn parameters(&self) -> &'static [ParamDesc] {
        const P: &[ParamDesc] = &[
            ParamDesc::frequency("frequency", "Base Frequency", 20.0, 20_000.0, 60.0),
            ParamDesc::number("q", "Q", 30.0, 3000.0, 60.0, ""),
            ParamDesc::db("gain_db", "Gain", -80.0, 5.0, -60.0),
            ParamDesc::number("harmonics", "Number of Harmonics", 1.0, 8.0, 8.0, ""),
            ParamDesc::percent("slope", "Harmonic Slope", 0.0, 100.0, 50.0),
            ParamDesc::choice("hum_only", "Output Hum Only", OFF_ON, 0),
        ];
        P
    }
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        if params.len() != 6 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "DeHummer takes 6 settings"));
        }
        Ok(Some(Box::new(HumRun::new(params, ctx.channels.len(), ctx.sample_rate))))
    }
    fn stream(&self, params: &[f64], channels: usize, sample_rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(HumRun::new(params, channels, sample_rate))))
    }
    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("DeHummer keeps filter state and runs only through begin"))
    }
}
