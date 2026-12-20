//! Per-chunk transform plan and streaming peak measurement for a batch operation chain.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::doc::DocState;
use crate::store::BLOCK_FRAMES;

use super::Op;

/// The ops folded into one per-chunk change. Measuring passes (normalize) run over the document
/// with the plan so far, so each op sees the result of the ones before it.
pub(super) struct Plan {
    gain: f32,
    mono: bool,
}

impl Plan {
    pub(super) fn new() -> Self {
        Self { gain: 1.0, mono: false }
    }

    pub(super) fn out_channels(&self, doc: &DocState) -> usize {
        if self.mono { 1 } else { doc.channel_count() }
    }

    /// Apply to `n` frames of `input`, filling `out`.
    pub(super) fn apply(&self, input: &[Vec<f32>], n: usize, out: &mut [Vec<f32>]) {
        if self.mono {
            let k = input.len().max(1) as f32;
            for i in 0..n {
                out[0][i] = input.iter().map(|c| c[i]).sum::<f32>() / k * self.gain;
            }
        } else {
            for (o, c) in out.iter_mut().zip(input) {
                for i in 0..n {
                    o[i] = c[i] * self.gain;
                }
            }
        }
    }

    /// Largest absolute sample of the document through the plan so far, read in chunks.
    pub(super) fn measure(&self, doc: &DocState, cancel: &AtomicBool) -> io::Result<f32> {
        let frames = doc.len_frames();
        let mut input = vec![vec![0f32; BLOCK_FRAMES]; doc.channel_count()];
        let mut out = vec![vec![0f32; BLOCK_FRAMES]; self.out_channels(doc)];
        let (mut at, mut peak) = (0u64, 0f32);
        while at < frames {
            if cancel.load(Ordering::Relaxed) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
            }
            let n = (frames - at).min(BLOCK_FRAMES as u64) as usize;
            for (ch, buf) in input.iter_mut().enumerate() {
                if doc.read(ch, at, &mut buf[..n])? != n {
                    return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "short read while measuring"));
                }
            }
            self.apply(&input, n, &mut out);
            peak = out.iter().flat_map(|c| c[..n].iter()).fold(peak, |p, x| if x.is_nan() { p } else { p.max(x.abs()) });
            at += n as u64;
        }
        Ok(peak)
    }

    pub(super) fn push(&mut self, op: &Op, doc: &DocState, cancel: &AtomicBool) -> io::Result<()> {
        match op {
            Op::Gain { db } => self.gain *= db_to_lin(*db),
            Op::ToMono => self.mono = true,
            Op::NormalizePeak { target_db } => {
                let peak = self.measure(doc, cancel)?;
                if peak > 0.0 && peak.is_finite() {
                    self.gain *= db_to_lin(*target_db) / peak;
                }
            }
        }
        Ok(())
    }
}

fn db_to_lin(db: f64) -> f32 {
    10f64.powf(db / 20.0) as f32
}
