//! DeReverb (B074): make a voice recorded in a live room sound closer by pulling down the part of
//! each spectrum that is probably the room's tail.
//!
//! Method, on the shared STFT engine ([`crate::stft`], Hann window, 75 % overlap). A reverberant
//! tail dies away at a steady rate, so the power in a bin now is mostly a decayed copy of the
//! power a short time ago. For each frame and bin the late-reverb power is estimated as the
//! (three-frame average of the) power one early-reflection delay back, scaled by the decay
//! the assumed reverb time gives over that delay. The share of the current power that this
//! explains, times the amount, is removed: the power gain is `max(floor, 1 - amount * late /
//! total)`. Gains are smoothed lightly across neighbouring bins and over a few frames (a
//! gain may rise at once but falls slowly, so attacks keep their edge).
//!
//! Streaming. The estimator needs only a bounded number of earlier frames, so a chunk is
//! processed by re-analysing that many frames of the document before it (the warm-up) and the
//! audio one FFT length on each side of it, read from the document. Each output sample is then
//! a function of the document alone and not of how the range was cut into chunks. Before the
//! first frame of the range the warm-up reads the audio ahead of the selection when there is
//! some, and silence at the start of the file.

mod run;

use std::io;

use run::DeReverbRun;

use super::{Effect, ParamDesc, Run, RunContext};
use crate::stft::Stft;

/// Spectral late-reverb reduction effect.
pub struct DeReverb;

/// How far back the early reflections end and the tail is assumed to begin, in milliseconds.
const EARLY_MS: f64 = 50.0;
/// Most frames over which gains are smoothed in time (at 100 % smoothing).
const MAX_SMOOTH_FRAMES: f64 = 6.0;

/// The tail estimate is scaled up a little: an estimate that is too low leaves reverb in.
pub(super) const OVER_SUBTRACT: f32 = 2.0;

const FFT_SIZES: &[&str] = &["1024", "2048", "4096"];

impl Effect for DeReverb {
    /// Returns the stable machine identifier (`"dereverb"`) for this effect.
    fn id(&self) -> &'static str {
        "dereverb"
    }
    /// Returns the display name (`"DeReverb"`) shown in the UI.
    fn name(&self) -> &'static str {
        "DeReverb"
    }
    /// Returns the 5 parameter descriptors: amount, reverb time, maximum reduction, smoothing, and FFT size.
    fn parameters(&self) -> &'static [ParamDesc] {
        const P: &[ParamDesc] = &[
            ParamDesc::percent("amount", "Amount", 0.0, 100.0, 50.0),
            ParamDesc::time("decay_ms", "Reverb time", 100.0, 5000.0, 600.0, "ms"),
            ParamDesc::db("floor_db", "Maximum reduction", -40.0, 0.0, -15.0),
            ParamDesc::percent("smoothing", "Smoothing", 0.0, 100.0, 50.0),
            ParamDesc::choice("fft_size", "FFT size", FFT_SIZES, 1),
        ];
        P
    }
    /// Creates a stateful offline [`Run`] configured from `params` and `ctx`.
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        let n: usize = FFT_SIZES[params[4] as usize].parse().map_err(|_| io::Error::other("bad FFT size"))?;
        let stft = Stft::new(n, 75).map_err(io::Error::other)?;
        let hop = stft.hop();
        let rate = f64::from(ctx.sample_rate);
        let delay = ((EARLY_MS / 1000.0 * rate / hop as f64).round() as usize).max(2);
        // Power falls 60 dB over the reverb time; this is the fall over the delay.
        let decay = 10f64.powf(-6.0 * (delay * hop) as f64 / rate / (params[1] / 1000.0)) as f32;
        let floor_amp = 10f64.powf(params[2] / 20.0) as f32;
        let smoothing = (params[3] / 100.0) as f32;
        let smooth_frames = (params[3] / 100.0 * MAX_SMOOTH_FRAMES).round() as usize;
        Ok(Some(Box::new(DeReverbRun {
            doc: ctx.doc.clone(),
            channels: ctx.channels.clone(),
            grid: ctx.range.start,
            pos: ctx.range.start,
            stft,
            amount: (params[0] / 100.0) as f32,
            delay,
            decay,
            floor_pow: floor_amp * floor_amp,
            smoothing,
            smooth_frames,
        })))
    }
    /// Unsupported stateless entry point; returns an error because DeReverb requires a stateful [`Run`].
    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("DeReverb runs only through a run"))
    }
}
