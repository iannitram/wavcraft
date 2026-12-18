//! DeEsser (f28, B028): turns sibilance down. Two modes: **Multiband** turns down only the band
//! above the frequency (SoundCraft's `soundcraft-dsp` de-esser, MIT OR Apache-2.0, a dynamic
//! shelf), **Broadband** turns the whole signal down when a high-pass detector finds sibilance.
//!
//! It keeps state across the 64 K-frame chunks of a run (filter memory and the envelope), so it
//! runs through [`Effect::begin`]; [`Effect::process`] alone refuses, as one chunk has no sample
//! rate and no envelope. [`Effect::stream`] gives the same processor for live use.
//!
//! The band is Audition's: a Center Frequency and a Bandwidth, so the processing starts at
//! `center - bandwidth / 2` (settings saved before the Bandwidth existed use the frequency as that
//! edge). **Output Sibilance Only** plays what is taken out instead of what is left, to hear
//! what the threshold catches.
//!
//! (f28 also carried a Compressor and a Hard Limiter; the owner's ruling 5 of 2026-10-26 keeps
//! B029's [`Dynamics`](super::dynamics::Dynamics), which already has both, and ports only this.)

mod hosted;
mod params;
mod processor;

#[cfg(test)]
mod tests;

use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};
use hosted::Hosted;
use params::{DEESS, band_edge, listen};
use processor::Proc;

pub struct DeEsser;

/// Build the I/O error returned when the hosted `soundcraft-dsp` de-esser plugin is missing.
fn unavailable() -> io::Error {
    io::Error::other("the de-esser plugin is not available in this build")
}

impl Effect for DeEsser {
    /// Return the stable effect identifier (`"deesser"`).
    fn id(&self) -> &'static str {
        "deesser"
    }
    /// Return the display name (`"DeEsser"`).
    fn name(&self) -> &'static str {
        "DeEsser"
    }
    /// Return the frequency, threshold, amount, mode, bandwidth, and listen parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        DEESS
    }
    /// Start an offline de-esser run configured for `ctx`'s sample rate and channel count.
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        let run = Proc::new(params, ctx.sample_rate, ctx.channels.len()).ok_or_else(unavailable)?;
        Ok(Some(Box::new(run)))
    }
    /// Reject stateless processing because the de-esser preserves filter and envelope state.
    fn process(&self, _: &[f64], _: u64, _: &[&[f32]], _: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "the de-esser keeps state between chunks and runs only through begin"))
    }
    /// Create a real-time Effects Rack de-esser stream, failing explicitly if multiband is unavailable.
    fn stream(&self, params: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        DeEsser::stream_with(params, channels, rate, |settings| Hosted::new("de_esser", rate, channels, settings))
    }
}

/// The rack's refusal when Multiband has no plugin: the rack must not pass audio through silently.
const NO_RACK_MULTIBAND: &str = "De-esser (Multiband) cannot run in the Effects Rack";

impl DeEsser {
    /// [`Effect::stream`] with the plugin supplied by `host` (Multiband only). Without one the
    /// rack is told [`NO_RACK_MULTIBAND`]: falling back to a copy would pass audio through.
    fn stream_with(
        params: &[f64],
        channels: usize,
        rate: u32,
        host: impl FnOnce(&[(&str, f64)]) -> Option<Hosted>,
    ) -> Result<Option<Box<dyn EffectStream>>, String> {
        if params.get(3).is_some_and(|m| *m < 0.5) {
            let host =
                host(&[("freq", band_edge(params)), ("threshold", params[1]), ("range", params[2])]).ok_or_else(|| NO_RACK_MULTIBAND.to_string())?;
            return Ok(Some(Box::new(Proc::multiband(host, listen(params)))));
        }
        Ok(Proc::new(params, rate, channels).map(|p| Box::new(p) as Box<dyn EffectStream>))
    }
}
