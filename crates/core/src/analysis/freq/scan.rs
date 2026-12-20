//! Single-frame and ranged FFT spectrum computation over a document's audio.

use std::io;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use rustfft::FftPlanner;
use rustfft::num_complex::Complex32;

use crate::doc::DocState;
use crate::doc::edit::ChannelMask;
use crate::store::BLOCK_FRAMES;

use super::spectrum::Spectrum;
use super::types::{FLOOR_DB, FftWindow, FreqError, check_size};

/// Windows and transforms, accumulating power per bin.
struct Analyser {
    fft: std::sync::Arc<dyn rustfft::Fft<f32>>,
    window: Vec<f32>,
    /// Divides a bin's magnitude into a sine's amplitude: half the window's sum.
    norm: f32,
    scratch: Vec<Complex32>,
}

impl Analyser {
    /// Plan a forward FFT of size `n`, precompute window coefficients, and calculate the coherent gain normalizer.
    fn new(n: usize, w: FftWindow) -> Analyser {
        let window = w.coefficients(n);
        // A real sine splits its amplitude evenly between positive and negative frequencies, so coherent gain is sum(w) / 2.
        let norm = window.iter().sum::<f32>() * 0.5;
        Analyser { fft: FftPlanner::new().plan_fft_forward(n), window, norm, scratch: vec![Complex32::new(0.0, 0.0); n] }
    }

    /// Add the power spectrum of `samples` (exactly the FFT size) into `power`.
    fn add(&mut self, samples: &[f32], power: &mut [f64]) {
        for ((s, w), c) in samples.iter().zip(&self.window).zip(self.scratch.iter_mut()) {
            *c = Complex32::new(s * w, 0.0);
        }
        self.fft.process(&mut self.scratch);
        let k = 1.0 / (self.norm as f64 * self.norm as f64);
        for (p, c) in power.iter_mut().zip(&self.scratch) {
            *p += (c.re as f64 * c.re as f64 + c.im as f64 * c.im as f64) * k;
        }
    }
}

/// Convert linear power to decibels (`10 * log10(power)`), clamped at `FLOOR_DB`.
fn to_db(power: f64) -> f32 {
    ((10.0 * power.max(1e-30).log10()) as f32).max(FLOOR_DB)
}

/// Average accumulated per-channel and mean power spectra over `count` windows and convert bins to dB.
fn finish(doc: &DocState, ids: Vec<usize>, n: usize, power: &[Vec<f64>], count: usize) -> Spectrum {
    let bins = n / 2 + 1;
    let c = count.max(1) as f64;
    let channels: Vec<Vec<f32>> = power.iter().map(|p| p.iter().map(|&v| to_db(v / c)).collect()).collect();
    let k = power.len().max(1) as f64;
    let mean = (0..bins).map(|b| to_db(power.iter().map(|p| p[b]).sum::<f64>() / k / c)).collect();
    Spectrum { sample_rate: doc.sample_rate(), fft_size: n, channel_ids: ids, channels, mean }
}

/// One windowed FFT centred on `frame`, per channel in `channels`.
pub fn spectrum_at(doc: &DocState, frame: u64, channels: ChannelMask, fft_size: usize, window: FftWindow) -> Result<Spectrum, FreqError> {
    check_size(fft_size)?;
    let ids = channels.active(doc.channel_count());
    if ids.is_empty() {
        return Err(FreqError::BadRequest("no channel is selected"));
    }
    let n = fft_size;
    let start = frame as i128 - (n / 2) as i128;
    let len = doc.len_frames() as i128;
    // The part of the window that lies inside the document.
    let from = start.max(0).min(len);
    let to = (start + n as i128).clamp(from, len);
    let mut an = Analyser::new(n, window);
    let mut power = vec![vec![0.0f64; n / 2 + 1]; ids.len()];
    let mut buf = vec![0.0f32; n];
    for (row, &c) in power.iter_mut().zip(&ids) {
        buf.fill(0.0);
        let at = (from - start) as usize;
        let want = (to - from) as usize;
        if want > 0 {
            let got = doc.read(c, from as u64, &mut buf[at..at + want])?;
            if got != want {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length").into());
            }
        }
        an.add(&buf, row);
    }
    Ok(finish(doc, ids, n, &power, 1))
}

/// The average spectrum of `range`. `Ok(None)` when `cancel` was set.
pub fn scan(
    doc: &DocState,
    range: Range<u64>,
    channels: ChannelMask,
    fft_size: usize,
    window: FftWindow,
    cancel: &AtomicBool,
) -> Result<Option<Spectrum>, FreqError> {
    scan_with_progress(doc, range, channels, fft_size, window, cancel, None)
}

/// [`scan`], also publishing how far it has got in thousandths.
pub fn scan_with_progress(
    doc: &DocState,
    range: Range<u64>,
    channels: ChannelMask,
    fft_size: usize,
    window: FftWindow,
    cancel: &AtomicBool,
    progress: Option<&AtomicU32>,
) -> Result<Option<Spectrum>, FreqError> {
    check_size(fft_size)?;
    let ids = channels.active(doc.channel_count());
    if ids.is_empty() {
        return Err(FreqError::BadRequest("no channel is selected"));
    }
    if range.start >= range.end || range.end > doc.len_frames() {
        return Err(FreqError::BadRequest("the range is empty or past the end of the file"));
    }
    let n = fft_size;
    let hop = n / 2;
    let mut an = Analyser::new(n, window);
    let mut power = vec![vec![0.0f64; n / 2 + 1]; ids.len()];
    // Per channel: the samples read and not yet dropped (at most one chunk plus one window).
    let mut pending: Vec<Vec<f32>> = vec![Vec::new(); ids.len()];
    let mut chunk = vec![0.0f32; BLOCK_FRAMES];
    let mut windows = 0usize;
    let total = range.end - range.start;
    let mut at = range.start;
    while at < range.end {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let m = (range.end - at).min(BLOCK_FRAMES as u64) as usize;
        for (p, &c) in pending.iter_mut().zip(&ids) {
            let got = doc.read(c, at, &mut chunk[..m])?;
            if got != m {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length").into());
            }
            p.extend_from_slice(&chunk[..m]);
        }
        at += m as u64;
        while pending[0].len() >= n {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            for (p, row) in pending.iter_mut().zip(power.iter_mut()) {
                an.add(&p[..n], row);
                p.drain(..hop);
            }
            windows += 1;
        }
        if let Some(pr) = progress {
            pr.store((((at - range.start) as u128 * 1000) / total as u128) as u32, Ordering::Relaxed);
        }
    }
    if windows == 0 {
        // A range shorter than the FFT: one window, padded with silence.
        for (p, row) in pending.iter_mut().zip(power.iter_mut()) {
            p.resize(n, 0.0);
            an.add(&p[..n], row);
        }
        windows = 1;
    }
    if let Some(pr) = progress {
        pr.store(1000, Ordering::Relaxed);
    }
    Ok(Some(finish(doc, ids, n, &power, windows)))
}
