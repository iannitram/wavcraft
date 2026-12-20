//! Guitar Suite, as Audition's: a Compressor, a Filter, a Distortion and an Amplifier box, each
//! with its own Bypass, in that order, and a Mix of the result with the dry sound.
//!
//! Measured on Audition 2025 (2026-12-09), each stage alone on the probe signal:
//! - The Amplifier boxes are linear and time-invariant (an impulse comes back the same on both
//!   channels and at any level; no harmonics): speaker-cabinet colourings 15 to 20 ms long. Each
//!   is rebuilt here from its measured magnitude response: a gain, a high-pass, a low-pass and
//!   ten peaking filters fitted by least squares ([`amp_fits::AMP_FITS`]; within 0.1 to 2 dB RMS).
//! - The Distortions are memoryless, odd-symmetric curves: Garage Fuzz is a `tanh` (4.5 times
//!   gain at 50 %, levelling at 0.316), Smooth Overdrive `sign(x)(1 - e^(-g|x|/c)) c` (5.8 times
//!   at 50 %, levelling at 0.19; its third harmonic grows with the level, not its square), and
//!   Straight Fuzz a hard clip (8.2 times at 50 %, at 0.207). The gain grows as a power of the
//!   Amount (to 40 to 45 dB at 100 %); Straight Fuzz's ceiling falls to 0.108 at 100 %.
//! - The Compressor and the Filter were not measured: the Compressor is a 2 to 8:1 compressor
//!   whose threshold falls with the Amount, made up to the same level; Retro is a 2-pole and Rez a
//!   steeper 4-pole resonant low-, high- or band-pass, and the Talkbox filters are three vowel
//!   formants (A, E, I, O, U) moved by the Frequency (1000 Hz leaves them in place) and sharpened
//!   by the Resonance.

mod amp_fits;
mod params;
mod run;
mod stages;

use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};
use params::PARAMS;
use run::SuiteRun;

pub use params::{
    BOX, BOX_BYPASS, BOXES, COMP_AMOUNT, COMP_BYPASS, DIST_AMOUNT, DIST_BYPASS, DIST_TYPE, DISTORTIONS, FILTER, FILTER_BYPASS, FILTER_FREQ,
    FILTER_RES, FILTER_TYPE, FILTER_TYPES, FILTERS, MIX,
};
pub use stages::distortion_curve;

pub struct GuitarSuite;

impl Effect for GuitarSuite {
    /// Returns the stable machine identifier (`"guitar_suite"`) for this effect.
    fn id(&self) -> &'static str {
        "guitar_suite"
    }
    /// Returns the display name (`"Guitar Suite"`) shown in the UI.
    fn name(&self) -> &'static str {
        "Guitar Suite"
    }
    /// Returns the 13 Guitar Suite parameter descriptors (compressor, filter, distortion, amp box, bypasses, and mix %).
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    /// Creates a stateful offline `Run` instance for `ctx.channels.len()` channels at `ctx.sample_rate` (Hz).
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(SuiteRun::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    /// Creates a real-time `EffectStream` for `channels` at `rate` (Hz); returns `Ok(None)` if `p.len() != 13`.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != PARAMS.len() {
            return Ok(None);
        }
        Ok(Some(Box::new(SuiteRun::new(p, channels, rate))))
    }
    /// Unsupported stateless entry point; always returns an error directing callers to `Effect::begin`.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Guitar Suite runs through Effect::begin"))
    }
}
