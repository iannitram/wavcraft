//! Lookahead latency abstraction ([`Latent`]), offline aligned runner ([`Ahead`]),
//! live Effects Rack stream wrapper ([`Live`]), and lookahead delay-line helper.

use std::collections::VecDeque;
use std::io;

use crate::doc::DocState;
use crate::effects::{EffectStream, Run, RunContext};

/// A processor with a fixed latency in frames (its output lags its input by that much).
pub(in crate::effects) trait Latent: Send {
    /// Return this processor's fixed lookahead latency in frames.
    fn latency(&self) -> usize;
    /// Process one multi-channel block from `input` into `output` without allocating.
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]);
    /// Reset all delay lines, envelopes, gain smoothers, and sidechain filters to rest.
    fn clear(&mut self);
}

/// The offline run of a [`Latent`]: it feeds the processor the audio `latency` frames ahead of
/// each chunk, read from the document (silence past the range), so the output lines up.
pub(in crate::effects) struct Ahead {
    doc: DocState,
    range: std::ops::Range<u64>,
    channels: Vec<usize>,
    inner: Box<dyn Latent>,
    primed: bool,
    bufs: Vec<Vec<f32>>,
    outs: Vec<Vec<f32>>,
}

impl Ahead {
    /// Wrap `inner` in an offline lookahead runner that reads ahead from `ctx.doc` to preserve alignment.
    pub(in crate::effects) fn new(ctx: &RunContext, inner: Box<dyn Latent>) -> Ahead {
        let n = ctx.channels.len();
        Ahead {
            doc: ctx.doc.clone(),
            range: ctx.range.clone(),
            channels: ctx.channels.clone(),
            inner,
            primed: false,
            bufs: vec![Vec::new(); n],
            outs: vec![Vec::new(); n],
        }
    }

    /// Read `len` frames from `from` for every channel into `bufs`, silence outside the range.
    fn read(&mut self, from: u64, len: usize) -> io::Result<()> {
        for (b, &ch) in self.bufs.iter_mut().zip(&self.channels) {
            b.clear();
            b.resize(len, 0.0);
            let lo = from.max(self.range.start);
            let hi = (from + len as u64).min(self.range.end);
            if hi > lo {
                let at = (lo - from) as usize;
                let want = (hi - lo) as usize;
                let got = self.doc.read(ch, lo, &mut b[at..at + want])?;
                if got != want {
                    return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length"));
                }
            }
        }
        Ok(())
    }

    /// Run `inner` over `len` frames currently staged in `self.bufs`, storing aligned output in `self.outs`.
    fn feed(&mut self, len: usize) {
        for o in self.outs.iter_mut() {
            o.clear();
            o.resize(len, 0.0);
        }
        let ins: Vec<&[f32]> = self.bufs.iter().map(|b| b.as_slice()).collect();
        let mut outs: Vec<&mut [f32]> = self.outs.iter_mut().map(|o| o.as_mut_slice()).collect();
        self.inner.run(&ins, &mut outs);
    }
}

impl Run for Ahead {
    /// Prime the lookahead buffer on the first chunk, then read `latency` frames ahead so output aligns with `first_frame`.
    fn process(&mut self, first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        let lat = self.inner.latency();
        if !self.primed {
            self.primed = true;
            if lat > 0 {
                self.read(first_frame, lat)?;
                self.feed(lat);
            }
        }
        let n = input.first().map_or(0, |c| c.len());
        self.read(first_frame + lat as u64, n)?;
        self.feed(n);
        for (o, src) in output.iter_mut().zip(&self.outs) {
            o.copy_from_slice(&src[..o.len().min(src.len())]);
        }
        Ok(())
    }
}

/// The rack stream of a [`Latent`] (it keeps its latency).
pub(in crate::effects) struct Live(pub(in crate::effects) Box<dyn Latent>);

impl EffectStream for Live {
    /// Forward a live Effects Rack audio block to the wrapped latent processor.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.0.run(input, output);
    }
    /// Clear the wrapped processor's internal delay lines and detector states.
    fn reset(&mut self) {
        self.0.clear();
    }
}

/// A delay line of `look` zeros with room to push before popping.
pub(in crate::effects::compressors) fn delay_line(look: usize) -> VecDeque<f32> {
    let mut d = VecDeque::with_capacity(look + 2);
    d.extend(std::iter::repeat_n(0.0f32, look));
    d
}
