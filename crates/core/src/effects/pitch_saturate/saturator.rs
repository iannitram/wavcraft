//! Saturator / soft-clip effect backed by `soundcraft-dsp` (f125).

use std::io;

use soundcraft_dsp::Plugin;
use soundcraft_dsp::plugins::harmonic::Saturator as ScSaturator;

use super::super::{Effect, ParamDesc, Run, RunContext};

/// Saturator / soft clip: drive, curve (soft = tanh, from `soundcraft-dsp`; hard = clip), output
/// gain and dry/wet mix. The output never exceeds the output gain, which acts as its ceiling.
pub struct Saturator;

const CURVES: &[&str] = &["Soft", "Hard"];

struct SatRun {
    soft: Option<ScSaturator>,
    drive: f32,
    mix: f32,
    ceiling: f32,
    buf: Vec<Vec<f32>>,
}

impl Run for SatRun {
    /// Processes one offline chunk from `input` into `output` using either soft `tanh` or hard-clip saturation.
    ///
    /// Both modes enforce `-self.ceiling..=self.ceiling` output clamping so output level never exceeds
    /// the configured linear output gain.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        let n = input.first().map_or(0, |c| c.len());
        if let Some(plugin) = self.soft.as_mut() {
            for (b, i) in self.buf.iter_mut().zip(input) {
                b.clear();
                b.extend_from_slice(i);
            }
            plugin.process(&mut self.buf, n);
            for (o, b) in output.iter_mut().zip(&self.buf) {
                for (d, s) in o.iter_mut().zip(b) {
                    *d = s.clamp(-self.ceiling, self.ceiling);
                }
            }
        } else {
            let (g, m, c) = (self.drive, self.mix, self.ceiling);
            for (o, i) in output.iter_mut().zip(input) {
                for (d, s) in o.iter_mut().zip(i.iter()) {
                    // Hard-clip driven signal at +/- 1.0, blend dry/wet, then scale and clamp to +/- ceiling.
                    let wet = (s * g).clamp(-1.0, 1.0);
                    *d = ((s * (1.0 - m) + wet * m) * c).clamp(-c, c);
                }
            }
        }
        Ok(())
    }
}

impl Effect for Saturator {
    /// Returns the stable machine identifier (`"saturator"`) for this effect.
    fn id(&self) -> &'static str {
        "saturator"
    }
    /// Returns the display name (`"Saturator"`) shown in the UI.
    fn name(&self) -> &'static str {
        "Saturator"
    }
    /// Returns the 4 Saturator parameter descriptors: `drive` (`0..=36` dB), `curve` (Soft/Hard), `output` (`-24..=12` dB), and `mix` (`0..=100` %).
    fn parameters(&self) -> &'static [ParamDesc] {
        const P: &[ParamDesc] = &[
            ParamDesc::db("drive", "Drive", 0.0, 36.0, 6.0),
            ParamDesc::choice("curve", "Curve", CURVES, 0),
            ParamDesc::db("output", "Output", -24.0, 12.0, 0.0),
            ParamDesc::percent("mix", "Mix", 0.0, 100.0, 100.0),
        ];
        P
    }
    /// Creates a `SatRun` from `params` (`drive` dB, `curve` index, `output` dB, `mix` %) for `ctx`.
    ///
    /// Converts `drive` and `output` from dB to linear gain via `10^(dB / 20)` and normalizes `mix`
    /// to `0.0..=1.0`; instantiates `ScSaturator` when `curve == 0.0` (Soft).
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        let db = |d: f64| 10f64.powf(d / 20.0) as f32;
        let soft = if params[1] == 0.0 {
            let mut p = ScSaturator::new();
            p.prepare(ctx.sample_rate as f32, 65_536, ctx.channels.len());
            p.set_param("drive", params[0] as f32);
            p.set_param("output", params[2] as f32);
            p.set_param("mix", params[3] as f32);
            p.reset();
            Some(p)
        } else {
            None
        };
        Ok(Some(Box::new(SatRun {
            soft,
            drive: db(params[0]),
            mix: params[3] as f32 / 100.0,
            ceiling: db(params[2]),
            buf: vec![Vec::new(); ctx.channels.len()],
        })))
    }
    /// Unsupported stateless entry point; always returns an error directing callers to `Effect::begin`.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Saturator runs through begin"))
    }
}
