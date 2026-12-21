//! Single-frame and ranged FFT spectrum computation over a document's audio.

use std::io;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::doc::DocState;
use crate::doc::edit::ChannelMask;
use crate::store::BLOCK_FRAMES;

mod fft;

use super::spectrum::Spectrum;
use super::types::{FftWindow, FreqError, check_size};
use fft::{Analyser, finish};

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
