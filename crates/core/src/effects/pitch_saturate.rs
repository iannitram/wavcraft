//! Pitch Shifter and Saturator (f125). Both reuse `soundcraft-dsp`'s realtime plugins (MIT OR
//! Apache-2.0) through [`Effect::begin`], so the plugin's state carries across `replace_range`
//! chunks.

use std::io;
use std::ops::Range;

use soundcraft_dsp::Plugin;
use soundcraft_dsp::plugins::pitch::PitchShifter as ScPitchShifter;

use super::{Effect, ParamDesc, Run, RunContext};
use crate::doc::DocState;

mod saturator;
pub use saturator::Saturator;

/// Pitch Shifter: semitones and cents, length kept. The plugin delays its output by half its
/// grain window, so the run feeds it that many frames ahead of the chunk and the result lines
/// up with the input.
pub struct PitchShift;

struct PitchRun {
    plugin: ScPitchShifter,
    doc: DocState,
    channels: Vec<usize>,
    end: u64,
    latency: u64,
    buf: Vec<Vec<f32>>,
}

impl PitchRun {
    /// Feed `frames` stream frames starting at `at` (zeros past the range's end); the plugin's
    /// output is left in `self.buf`.
    fn feed(&mut self, at: u64, frames: usize) -> io::Result<()> {
        for (k, ch) in self.channels.iter().enumerate() {
            let b = &mut self.buf[k];
            b.clear();
            b.resize(frames, 0.0);
            let n = (self.end.saturating_sub(at)).min(frames as u64) as usize;
            if n > 0 {
                self.doc.read(*ch, at, &mut b[..n])?;
            }
        }
        self.plugin.process(&mut self.buf, frames);
        Ok(())
    }
}

impl Run for PitchRun {
    /// Produces `input[0].len()` latency-compensated pitch-shifted frames for `first_frame` into `output`.
    ///
    /// Reads `self.latency` frames ahead of `first_frame` (zero-padded past `self.end`) so the
    /// plugin's half-grain-window delay aligns with the original timeline position.
    fn process(&mut self, first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        let n = input.first().map_or(0, |c| c.len());
        self.feed(first_frame + self.latency, n)?;
        for (o, b) in output.iter_mut().zip(&self.buf) {
            o.copy_from_slice(&b[..n]);
        }
        Ok(())
    }
}

impl Effect for PitchShift {
    /// Returns the stable machine identifier (`"pitch_shift"`) for this effect.
    fn id(&self) -> &'static str {
        "pitch_shift"
    }
    /// Returns the display name (`"Pitch Shifter"`) shown in the UI.
    fn name(&self) -> &'static str {
        "Pitch Shifter"
    }
    /// Returns the 2 Pitch Shifter parameter descriptors: `semitones` (`-24.0..=24.0`) and `cents` (`-100.0..=100.0`).
    fn parameters(&self) -> &'static [ParamDesc] {
        const P: &[ParamDesc] =
            &[ParamDesc::number("semitones", "Semitones", -24.0, 24.0, 0.0, ""), ParamDesc::number("cents", "Cents", -100.0, 100.0, 0.0, "")];
        P
    }
    /// Initializes `ScPitchShifter` from `params` (`[semitones, cents]`) and primes its `latency` frames from `ctx.range.start`.
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        let mut plugin = ScPitchShifter::new();
        plugin.prepare(ctx.sample_rate as f32, 65_536, ctx.channels.len());
        plugin.set_param("semitones", params[0] as f32);
        plugin.set_param("cents", params[1] as f32);
        plugin.reset();
        let latency = plugin.latency() as u64;
        let Range { start, end } = ctx.range;
        let mut run =
            PitchRun { plugin, doc: ctx.doc.clone(), channels: ctx.channels.clone(), end, latency, buf: vec![Vec::new(); ctx.channels.len()] };
        // Prime: the first `latency` stream frames come out as the plugin's own delay.
        run.feed(start, latency as usize)?;
        Ok(Some(Box::new(run)))
    }
    /// Unsupported stateless entry point; always returns an error directing callers to `Effect::begin`.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Pitch Shifter runs through begin"))
    }
}
