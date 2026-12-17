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

use std::io;

use soundcraft_dsp::biquad::{Biquad, FilterType};
use soundcraft_dsp::{Plugin, db_to_gain, gain_to_db};

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

/// Per-sample smoothing coefficient for a time constant in milliseconds.
fn coef(ms: f64, rate: f64) -> f32 {
    let n = ms * 0.001 * rate;
    if n < 1.0e-3 { 0.0 } else { (-1.0 / n).exp() as f32 }
}

/// A SoundCraft plugin over slices (it wants one `Vec<f32>` per channel).
struct Hosted {
    plugin: Box<dyn Plugin>,
    bufs: Vec<Vec<f32>>,
}

impl Hosted {
    /// Instantiate and configure a `soundcraft-dsp` plugin with pre-sized channel scratch buffers.
    fn new(id: &str, rate: u32, channels: usize, settings: &[(&str, f64)]) -> Option<Hosted> {
        let mut plugin = soundcraft_dsp::create(id)?;
        plugin.prepare(rate as f32, 65_536, channels);
        for (k, v) in settings {
            plugin.set_param(k, *v as f32);
        }
        Some(Hosted { plugin, bufs: vec![Vec::new(); channels] })
    }

    /// Copy channel slices into the plugin's owned buffers, run it in place, and copy results back.
    fn run(&mut self, io: &mut [&mut [f32]]) {
        let n = io.first().map_or(0, |b| b.len());
        for (b, src) in self.bufs.iter_mut().zip(io.iter()) {
            b.clear();
            b.extend_from_slice(src);
        }
        self.plugin.process(&mut self.bufs, n);
        for (dst, b) in io.iter_mut().zip(&self.bufs) {
            dst.copy_from_slice(&b[..n]);
        }
    }
}

pub struct DeEsser;

const DEESS: &[ParamDesc] = &[
    ParamDesc::number("frequency_hz", "Center Frequency", 1000.0, 16000.0, 5000.0, "Hz"),
    ParamDesc::db("threshold_db", "Threshold", -80.0, 0.0, -30.0),
    ParamDesc::db("amount_db", "Amount", 0.0, 40.0, 10.0),
    ParamDesc::choice("mode", "Mode", &["Multiband", "Broadband"], 0),
    ParamDesc::number("bandwidth_hz", "Bandwidth", 0.0, 12000.0, 3000.0, "Hz"),
    ParamDesc::choice("sibilance_only", "Output Sibilance Only", &["off", "on"], 0),
];

/// Where the processed band starts: `center - bandwidth / 2` (the center alone for settings
/// without a bandwidth), kept between 500 Hz and 20 kHz.
fn band_edge(p: &[f64]) -> f64 {
    (p[0] - p.get(4).copied().unwrap_or(0.0) / 2.0).clamp(500.0, 20_000.0)
}

/// Whether Output Sibilance Only is on.
fn listen(p: &[f64]) -> bool {
    p.get(5).is_some_and(|v| *v >= 0.5)
}

/// One inner processor, either mode: works in place on one slice per active channel.
enum InnerProc {
    Multiband(Hosted),
    Broadband { hp: Vec<Biquad>, env: f32, att: f32, rel: f32, thr: f32, amount: f32 },
}

/// One de-esser run, with optional Output Sibilance Only (`listen`) computed directly from
/// `input - output` inside `run_into` so the audio thread allocates nothing.
struct Proc {
    inner: InnerProc,
    listen: bool,
}

impl InnerProc {
    /// Process `io` in place using either the multiband dynamic shelf or broadband high-pass detector.
    fn run(&mut self, io: &mut [&mut [f32]]) {
        match self {
            InnerProc::Multiband(host) => host.run(io),
            InnerProc::Broadband { hp, env, att, rel, thr, amount } => {
                let frames = io.first().map_or(0, |b| b.len());
                for i in 0..frames {
                    let mut level = 0.0f32;
                    for (b, f) in io.iter().zip(hp.iter_mut()) {
                        level = level.max(f.process_sample(b[i]).abs());
                    }
                    // One-pole peak follower: fast attack (0.5 ms) catches sibilant transients, slower release (60 ms) avoids pumping.
                    let c = if level > *env { *att } else { *rel };
                    *env = level + (*env - level) * c;
                    if !env.is_finite() {
                        *env = 0.0;
                    }
                    // 1:inf excess above threshold, capped at the configured maximum reduction amount.
                    let gr = (gain_to_db(*env) - *thr).clamp(0.0, *amount);
                    let g = db_to_gain(-gr);
                    for b in io.iter_mut() {
                        b[i] *= g;
                    }
                }
            }
        }
    }

    /// Clear plugin or biquad filter state and zero the broadband detector envelope.
    fn reset(&mut self) {
        match self {
            InnerProc::Multiband(host) => {
                host.plugin.reset();
                // The next run clears these anyway; clearing now leaves no old samples behind.
                for b in &mut host.bufs {
                    b.clear();
                }
            }
            InnerProc::Broadband { hp, env, .. } => {
                for b in hp {
                    b.reset();
                }
                *env = 0.0;
            }
        }
    }
}

impl Proc {
    /// Construct a multiband or broadband de-esser processor from parameter slice `p`.
    fn new(p: &[f64], rate: u32, channels: usize) -> Option<Proc> {
        let inner = if p[3] < 0.5 {
            InnerProc::Multiband(Hosted::new("de_esser", rate, channels, &[("freq", band_edge(p)), ("threshold", p[1]), ("range", p[2])])?)
        } else {
            let r = f64::from(rate);
            let edge = band_edge(p) as f32;
            let hp = (0..channels).map(|_| Biquad::design(FilterType::HighPass, edge, std::f32::consts::FRAC_1_SQRT_2, 0.0, rate as f32)).collect();
            InnerProc::Broadband { hp, env: 0.0, att: coef(0.5, r), rel: coef(60.0, r), thr: p[1] as f32, amount: p[2] as f32 }
        };
        Some(Proc { inner, listen: listen(p) })
    }

    /// Copy `input` into `output`, process `output` in place, and subtract from `input` when
    /// Output Sibilance Only is enabled (zero allocations).
    fn run_into(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        for (o, i) in output.iter_mut().zip(input) {
            o.copy_from_slice(i);
        }
        self.inner.run(output);
        if self.listen {
            for (o, i) in output.iter_mut().zip(input) {
                for (y, x) in o.iter_mut().zip(i.iter()) {
                    *y = *x - *y;
                }
            }
        }
    }
}

impl Run for Proc {
    /// Process one offline chunk through the stateful de-esser.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_into(input, output);
        Ok(())
    }
}

impl EffectStream for Proc {
    /// Process one live Effects Rack audio block.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_into(input, output);
    }

    /// Reset the inner de-esser filters and detector envelope.
    fn reset(&mut self) {
        self.inner.reset();
    }
}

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
            return Ok(Some(Box::new(Proc { inner: InnerProc::Multiband(host), listen: listen(params) })));
        }
        Ok(Proc::new(params, rate, channels).map(|p| Box::new(p) as Box<dyn EffectStream>))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARAMS_MULTIBAND: [f64; 4] = [6000.0, -30.0, 10.0, 0.0];
    #[test]
    fn multiband_without_the_plugin_is_refused_in_the_rack() {
        let refused = DeEsser::stream_with(&PARAMS_MULTIBAND, 1, 48_000, |_| None);
        assert_eq!(refused.err().as_deref(), Some(NO_RACK_MULTIBAND));
    }
}
