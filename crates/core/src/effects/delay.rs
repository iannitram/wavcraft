//! Delay: separate delay time (-500 to +500 ms), dry/wet Mix and Invert for the left and right
//! channels, without feedback (Echo provides feedback). A negative time shifts that channel's wet
//! copy earlier than the dry signal; the offline run reads ahead inside the selection, and copies
//! falling past either end of the selection are cut there (keeping the length unchanged). In the
//! Effects Rack, both the wet copy and the dry path are offset by the most negative time so the
//! relative lead/lag between dry and wet (and between channels) is preserved without lookahead. A
//! mono file, and odd channels of a file with more than two, use the left settings.

use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

/// Indexes of the settings.
pub const LEFT_MS: usize = 0;
pub const LEFT_MIX: usize = 1;
pub const LEFT_INVERT: usize = 2;
pub const RIGHT_MS: usize = 3;
pub const RIGHT_MIX: usize = 4;
pub const RIGHT_INVERT: usize = 5;

pub struct Delay;

const PARAMS: [ParamDesc; 6] = [
    ParamDesc::time("left_ms", "Left Delay Time", -500.0, 500.0, 120.0, "ms"),
    ParamDesc::percent("left_mix", "Left Mix", 0.0, 100.0, 75.0),
    ParamDesc::choice("left_invert", "Left Invert", &["off", "on"], 0),
    ParamDesc::time("right_ms", "Right Delay Time", -500.0, 500.0, 180.0, "ms"),
    ParamDesc::percent("right_mix", "Right Mix", 0.0, 100.0, 65.0),
    ParamDesc::choice("right_invert", "Right Invert", &["off", "on"], 0),
];

impl Effect for Delay {
    /// Return the stable effect identifier (`"delay"`).
    fn id(&self) -> &'static str {
        "delay"
    }
    /// Return the display name (`"Delay"`).
    fn name(&self) -> &'static str {
        "Delay"
    }
    /// Return the left/right delay time, mix, and phase-invert parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    /// Start an offline delay run that reads shifted taps directly from the document.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        let sides = ctx
            .channels
            .iter()
            .map(|&c| {
                let (ms, dry, wet) = side(p, c % 2 == 1);
                ((ms / 1000.0 * f64::from(ctx.sample_rate)).round() as i64, dry, wet)
            })
            .collect();
        Ok(Some(Box::new(OfflineDelay { doc: ctx.doc.clone(), range: ctx.range.clone(), channels: ctx.channels.clone(), sides, buf: Vec::new() })))
    }
    /// Create a real-time Effects Rack delay stream with causal dry/wet alignment.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != PARAMS.len() {
            return Ok(None);
        }
        let list: Vec<usize> = (0..channels).collect();
        Ok(Some(Box::new(DelayRun::new(p, &list, rate))))
    }
    /// Reject stateless processing because delay taps require sample rate and shift context.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Delay runs through Effect::begin"))
    }
}

/// One side's time (ms), dry and signed wet gains.
fn side(p: &[f64], right: bool) -> (f64, f32, f32) {
    let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
    let (ms, mix, inv) = if right { (RIGHT_MS, RIGHT_MIX, RIGHT_INVERT) } else { (LEFT_MS, LEFT_MIX, LEFT_INVERT) };
    let mix = (get(mix, 50.0) / 100.0).clamp(0.0, 1.0);
    let sign = if get(inv, 0.0) >= 0.5 { -1.0 } else { 1.0 };
    (get(ms, 0.0).clamp(-500.0, 500.0), (1.0 - mix) as f32, (sign * mix) as f32)
}

/// The offline run: each channel's copy is read from the document `frames` earlier (later, for a
/// negative time), inside the range.
struct OfflineDelay {
    doc: crate::doc::DocState,
    range: std::ops::Range<u64>,
    channels: Vec<usize>,
    /// Per channel: delay in frames (negative is ahead), dry gain, wet gain.
    sides: Vec<(i64, f32, f32)>,
    buf: Vec<f32>,
}

impl Run for OfflineDelay {
    /// Read each channel's shifted wet tap from the document range and blend it with dry input.
    fn process(&mut self, first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        for (k, (i, o)) in input.iter().zip(output.iter_mut()).enumerate() {
            let (Some(&(frames, dry, wet)), Some(&channel)) = (self.sides.get(k), self.channels.get(k)) else { continue };
            let n = i.len();
            self.buf.clear();
            self.buf.resize(n, 0.0);
            // Positive delay reads earlier frames; negative delay reads ahead; out-of-range taps stay zero.
            let from = first_frame as i64 - frames;
            let lo = from.max(self.range.start as i64);
            let hi = (from + n as i64).min(self.range.end as i64);
            if hi > lo {
                let at = (lo - from) as usize;
                let want = (hi - lo) as usize;
                let got = self.doc.read(channel, lo as u64, &mut self.buf[at..at + want])?;
                if got != want {
                    return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length"));
                }
            }
            for ((x, y), d) in i.iter().zip(o.iter_mut()).zip(&self.buf) {
                *y = dry * x + wet * d;
            }
        }
        Ok(())
    }
}

/// One channel's delay line: `line` delays the wet copy and `dry_line` delays the dry signal when
/// any channel uses a negative delay time so relative wet-before-dry timing is preserved in the
/// rack stream.
struct Line {
    line: Vec<f32>,
    at: usize,
    dry_line: Vec<f32>,
    dry_at: usize,
    dry: f32,
    wet: f32,
}

/// The Effects Rack's stream: delay lines offset by `-earliest` when any channel is negative.
struct DelayRun {
    lines: Vec<Line>,
}

impl DelayRun {
    /// `channels` are the document channels being processed (their parity picks left or right).
    fn new(p: &[f64], channels: &[usize], rate: u32) -> DelayRun {
        let sides: Vec<_> = channels.iter().map(|&c| side(p, c % 2 == 1)).collect();
        // Shift all taps by -earliest so negative delays become causal while preserving dry/wet timing.
        let earliest = sides.iter().map(|s| s.0).fold(0.0f64, f64::min);
        let dry_frames = ((-earliest) / 1000.0 * f64::from(rate)).round().max(0.0) as usize;
        let lines = sides
            .into_iter()
            .map(|(ms, dry, wet)| {
                let frames = ((ms - earliest) / 1000.0 * f64::from(rate)).round().max(0.0) as usize;
                Line { line: vec![0.0; frames], at: 0, dry_line: vec![0.0; dry_frames], dry_at: 0, dry, wet }
            })
            .collect();
        DelayRun { lines }
    }

    /// Advance per-channel dry and wet circular delay lines and mix them into `output`.
    fn run_into(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        for ((i, o), l) in input.iter().zip(output.iter_mut()).zip(self.lines.iter_mut()) {
            for (x, y) in i.iter().zip(o.iter_mut()) {
                let dry_sample = if l.dry_line.is_empty() {
                    *x
                } else {
                    let d = l.dry_line[l.dry_at];
                    l.dry_line[l.dry_at] = *x;
                    l.dry_at = (l.dry_at + 1) % l.dry_line.len();
                    d
                };
                let delayed = if l.line.is_empty() {
                    *x
                } else {
                    let d = l.line[l.at];
                    l.line[l.at] = *x;
                    l.at = (l.at + 1) % l.line.len();
                    d
                };
                *y = l.dry * dry_sample + l.wet * delayed;
            }
        }
    }
}

impl Run for DelayRun {
    /// Process one offline chunk through the streaming delay lines.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_into(input, output);
        Ok(())
    }
}

impl EffectStream for DelayRun {
    /// Process one live Effects Rack audio block without allocating.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_into(input, output);
    }
    /// Clear both wet and dry circular delay buffers and rewind their write pointers.
    fn reset(&mut self) {
        for l in &mut self.lines {
            l.line.iter_mut().for_each(|v| *v = 0.0);
            l.at = 0;
            l.dry_line.iter_mut().for_each(|v| *v = 0.0);
            l.dry_at = 0;
        }
    }
}
