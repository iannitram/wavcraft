//! Noise Reduction (process), B067: attenuate what looks like the captured noise print, bin by
//! bin, in the shared STFT engine ([`crate::stft`]). Our own design, a gain mask:
//!
//! 1. Per FFT frame and bin, compare the signal's magnitude with the print's (scaled to this FFT
//!    size, [`NoisePrint::magnitudes`]) times a fixed margin ([`MARGIN`]). At or below it the bin
//!    is noise and gets the floor gain (`reduce_db`, scaled by `reduction`); from one to two
//!    times it, a smooth ramp up to unity; above that it is signal and passes untouched.
//! 2. Frequency smoothing: a bin's gain is never below the local average of its neighbours', so
//!    the edges of a partial or tone keep their level and isolated bins do not flicker.
//! 3. Spectral decay: a gain that was high falls back no faster than a set rate, so the tail of
//!    a note is not chopped.
//! 4. Time smoothing: the gain is blended with the previous frame's, against musical-noise
//!    flutter.
//!
//! Steps 3 and 4 carry state from frame to frame. The run hands it from each chunk to the next,
//! so the output does not depend on the block size; [`WARMUP`] frames prime it where a run
//! starts. The run reads its context from its own snapshot of the document (see
//! `docs/design/f29-stft-seam.md`).
//! Audition's controls are a behaviour reference only: no code or presets from any other
//! program.

mod run;

use std::io;

use super::{Effect, ParamDesc, Run, RunContext};
use crate::noise::{self, NoisePrint};
use crate::stft::Stft;
use run::NrRun;

/// A bin counts as noise up to this multiple of the print's mean magnitude. Noise bins are
/// Rayleigh-distributed around the mean, so a margin of 3.5 leaves about 0.01 % of them above it.
const MARGIN: f32 = 3.5;
/// The few bins that pass, and the decay and smoothing that spread them, would leave the measured
/// reduction a hair under the asked one, so noise bins get this much more than `reduce_db`.
const ALLOWANCE_DB: f32 = 0.25;
/// Frames analysed before a run's first chunk to prime the decay and smoothing state.
const WARMUP: usize = 16;
const SIZES: [usize; 6] = [512, 1024, 2048, 4096, 8192, 16384];

pub struct NoiseReduction;

const P: &[ParamDesc] = &[
    ParamDesc::db("reduce_db", "Reduce by", 1.0, 100.0, 16.0),
    ParamDesc::percent("reduction", "Noise reduction", 0.0, 100.0, 50.0),
    ParamDesc::percent("smoothing_freq", "Smoothing over frequency", 0.0, 100.0, 20.0),
    ParamDesc::percent("smoothing_time", "Smoothing over time", 0.0, 100.0, 25.0),
    ParamDesc::percent("decay", "Spectral decay rate", 0.0, 100.0, 65.0),
    ParamDesc::choice("fft_size", "FFT size", &["512", "1024", "2048", "4096", "8192", "16384"], 3),
    ParamDesc::choice("noise_only", "Output noise only", &["Off", "On"], 0),
];

/// Returns the selected FFT window size from `params`.
fn size(params: &[f64]) -> usize {
    SIZES[(params.get(5).copied().unwrap_or(2.0) as usize).min(SIZES.len() - 1)]
}

/// The per-bin threshold of a print for an `n`-point FFT: the print's noise magnitude times
/// [`MARGIN`], never below 1e-12. A bin above it is signal, not noise.
fn threshold(print: &NoisePrint, channel: usize, n: usize) -> Vec<f32> {
    print.magnitudes(channel, n).iter().map(|m| (m * MARGIN).max(1e-12)).collect()
}

/// The threshold curve in dB, one value per FFT bin (`n / 2 + 1` values, `n` from the FFT size
/// in `params`), for channel `channel` of `print`. It is the curve the processor compares each
/// bin's magnitude with, and it depends only on the print, the channel and the FFT size.
pub fn threshold_curve_db(print: &NoisePrint, channel: usize, params: &[f64]) -> Vec<f64> {
    threshold(print, channel, size(params)).iter().map(|&t| 20.0 * f64::from(t).log10()).collect()
}

impl Effect for NoiseReduction {
    /// Returns the stable identifier `"noise_reduction"`.
    fn id(&self) -> &'static str {
        "noise_reduction"
    }
    /// Returns the display name `"Noise Reduction"`.
    fn name(&self) -> &'static str {
        "Noise Reduction"
    }
    /// Returns the parameter descriptors for Noise Reduction.
    fn parameters(&self) -> &'static [ParamDesc] {
        P
    }
    /// Starts a stateful Noise Reduction run using the currently captured noise print.
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        let bad = |why: String| io::Error::new(io::ErrorKind::InvalidInput, why);
        let Some(print) = noise::current() else {
            return Err(bad("Capture a noise print first: select some noise, then Capture Noise Print (Shift+P)".to_string()));
        };
        if print.sample_rate != ctx.sample_rate {
            return Err(bad(format!("The noise print is {} Hz but this file is {} Hz", print.sample_rate, ctx.sample_rate)));
        }
        let stft = Stft::new(size(params), 75).map_err(bad)?;
        let run = NrRun::new(ctx.doc.clone(), print, ctx.channels.clone(), ctx.range.start, params.to_vec(), stft);
        Ok(Some(Box::new(run)))
    }
    /// Unsupported stateless entry point; Noise Reduction requires `Effect::begin`.
    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Noise Reduction needs a run (Effect::begin)"))
    }
}
