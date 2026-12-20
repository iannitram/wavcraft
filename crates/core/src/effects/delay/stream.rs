//! Real-time streaming delay line runner for the Effects Rack.

use std::io;

use super::super::{EffectStream, Run};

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
pub(super) struct DelayRun {
    lines: Vec<Line>,
}

impl DelayRun {
    /// `channels` are the document channels being processed (their parity picks left or right).
    pub(super) fn new(p: &[f64], channels: &[usize], rate: u32) -> DelayRun {
        let sides: Vec<_> = channels.iter().map(|&c| super::side(p, c % 2 == 1)).collect();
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
