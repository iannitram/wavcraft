//! Stateful multiband and broadband de-esser DSP processors.

use std::io;

use soundcraft_dsp::biquad::{Biquad, FilterType};
use soundcraft_dsp::{db_to_gain, gain_to_db};

use super::super::{EffectStream, Run};
use super::hosted::Hosted;
use super::params::{band_edge, listen};

/// Per-sample smoothing coefficient for a time constant in milliseconds.
fn coef(ms: f64, rate: f64) -> f32 {
    let n = ms * 0.001 * rate;
    if n < 1.0e-3 { 0.0 } else { (-1.0 / n).exp() as f32 }
}

/// One inner processor, either mode: works in place on one slice per active channel.
enum InnerProc {
    Multiband(Hosted),
    Broadband { hp: Vec<Biquad>, env: f32, att: f32, rel: f32, thr: f32, amount: f32 },
}

/// One de-esser run, with optional Output Sibilance Only (`listen`) computed directly from
/// `input - output` inside `run_into` so the audio thread allocates nothing.
pub(super) struct Proc {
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
            InnerProc::Multiband(host) => host.reset(),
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
    pub(super) fn new(p: &[f64], rate: u32, channels: usize) -> Option<Proc> {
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

    /// Construct a multiband processor from a pre-instantiated [`Hosted`] plugin.
    pub(super) fn multiband(host: Hosted, listen: bool) -> Proc {
        Proc { inner: InnerProc::Multiband(host), listen }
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
