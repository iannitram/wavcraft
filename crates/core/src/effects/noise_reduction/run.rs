//! Stateful STFT gain-mask runner for [`super::NoiseReduction`].

use std::io;
use std::sync::Arc;

use super::super::Run;
use super::{ALLOWANCE_DB, WARMUP, threshold};
use crate::doc::DocState;
use crate::noise::NoisePrint;
use crate::stft::{Placement, Stft, read_padded};

/// One run: a snapshot of the document to read each chunk's context from, and the settings.
pub(super) struct NrRun {
    doc: DocState,
    print: Arc<NoisePrint>,
    channels: Vec<usize>,
    range_start: u64,
    params: Vec<f64>,
    stft: Stft,
    /// Where the last chunk left off; `None` before the first.
    carry: Option<Carry>,
}

/// The decay and smoothing state handed from one chunk to the next, so that where the chunks
/// are cut does not show: each channel's gains after the last STFT frame that ends before the
/// next chunk begins (the later ones overlap it and are analysed again).
struct Carry {
    /// The document frame the next chunk starts at, if it follows on.
    next: u64,
    gains: Vec<Vec<f32>>,
}

impl NrRun {
    /// Creates a new Noise Reduction run from a document snapshot, noise print, and STFT engine.
    pub(super) fn new(doc: DocState, print: Arc<NoisePrint>, channels: Vec<usize>, range_start: u64, params: Vec<f64>, stft: Stft) -> Self {
        NrRun { doc, print, channels, range_start, params, stft, carry: None }
    }
}

impl Run for NrRun {
    /// Processes one chunk with frequency smoothing, spectral decay, and time smoothing. A chunk
    /// that follows the last one resumes its state; any other is primed with warmup frames.
    fn process(&mut self, first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        let params = &self.params;
        let stft = &self.stft;
        let n = stft.size();
        let bins = stft.bins();
        let floor = 10f32.powf(-((params[0] * params[1] / 100.0) as f32 + ALLOWANCE_DB * (params[1] / 100.0) as f32) / 20.0);
        let width = (params[2] / 100.0 * 16.0).round() as usize;
        let decay = 0.98 * (params[4] / 100.0) as f32;
        let blend = 0.8 * (params[3] / 100.0) as f32;
        let noise_only = params[6] >= 1.0;
        // `first_frame` is already a document frame: `range_start` is only the grid origin.
        let context = n + WARMUP * stft.hop();
        let in_abs = first_frame as i64 - context as i64;
        let out_abs = first_frame as i64;
        let frames = output.first().map_or(0, |o| o.len()) as u64;
        if frames == 0 {
            return Ok(());
        }
        let resume = self.carry.take().filter(|c| c.next == first_frame);
        let end = first_frame + frames;
        // STFT frames are numbered from the grid origin. A chunk's first is the first one that
        // reaches into it.
        let (grid, hop) = (self.range_start as i64, stft.hop() as i64);
        let first_of = |at: u64| -(-(at as i64 - n as i64 + 1 - grid)).div_euclid(hop);
        let keep_at = first_of(end);
        let warmup = if resume.is_some() { 0 } else { WARMUP };
        let mut kept = Vec::with_capacity(self.channels.len());
        for (index, ((out, inp), &channel)) in output.iter_mut().zip(input).zip(&self.channels).enumerate() {
            let audio = read_padded(&self.doc, channel, in_abs, context + out.len() + context)?;
            let limit = threshold(&self.print, channel, n);
            let mut raw = vec![0.0f32; bins];
            let mut held = vec![0.0f32; bins];
            let mut last = vec![0.0f32; bins];
            let mut sums = vec![0.0f32; bins + 1];
            let mut primed = false;
            if let Some(gains) = resume.as_ref().and_then(|c| c.gains.get(index)) {
                last.copy_from_slice(gains);
                primed = true;
            }
            let mut frame = first_of(first_frame) - warmup as i64;
            let place = Placement { input_abs: in_abs, out_abs, grid, warmup };
            stft.process(&audio, out, place, |spec| {
                if frame == keep_at {
                    kept.push(last.clone());
                }
                frame += 1;
                for k in 0..bins {
                    let t = (spec[k].norm() / limit[k] - 1.0).clamp(0.0, 1.0);
                    raw[k] = floor + (1.0 - floor) * t * t * (3.0 - 2.0 * t);
                }
                if width > 0 {
                    for k in 0..bins {
                        sums[k + 1] = sums[k] + raw[k];
                    }
                    for k in 0..bins {
                        let (a, b) = (k.saturating_sub(width), (k + width + 1).min(bins));
                        let mean = (sums[b] - sums[a]) / (b - a) as f32;
                        held[k] = raw[k].max(mean);
                    }
                } else {
                    held.copy_from_slice(&raw);
                }
                for k in 0..bins {
                    let g = if primed { held[k].max(decay * last[k]) } else { held[k] };
                    let g = if primed { blend * last[k] + (1.0 - blend) * g } else { g };
                    last[k] = g;
                    spec[k] *= g;
                }
                primed = true;
            });
            if noise_only {
                for (o, i) in out.iter_mut().zip(inp.iter()) {
                    *o = *i - *o;
                }
            }
        }
        self.carry = Some(Carry { next: end, gains: kept });
        Ok(())
    }
}
