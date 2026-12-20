//! Streamed 30-second 16 kHz mono windows over a [`DocState`].

use std::io;
use std::ops::Range;

use super::{SAMPLE_RATE, WINDOW_SAMPLES};
use crate::doc::DocState;
use crate::resample::{Quality, Resampler};

/// Source frames read from the store per call.
const READ_CHUNK: usize = 65_536;

/// One 30-second window of the document at 16 kHz mono.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    /// Which window: 0 for the first.
    pub index: usize,
    /// The source frame (at the document's rate) the window's first sample falls on, rounded down.
    pub offset: u64,
    /// Exactly [`WINDOW_SAMPLES`] samples; past the end of the document they are 0.
    pub samples: Vec<f32>,
}

/// The source frame (at `rate`) that 16 kHz sample `n` of the whole document falls on, rounded
/// to the nearest frame.
pub fn source_frame(n: u64, rate: u32) -> u64 {
    let rate = u128::from(rate);
    let den = u128::from(SAMPLE_RATE);
    u64::try_from((u128::from(n) * rate + den / 2) / den).unwrap_or(u64::MAX)
}

/// The windows of a document, one at a time ([`windows`]).
pub struct Windows<'a> {
    doc: &'a DocState,
    resampler: Resampler,
    /// 16 kHz samples the whole document makes.
    out_total: u64,
    total: usize,
    next: usize,
    failed: bool,
}

/// The document as 16 kHz mono windows: the channels averaged, resampled with the playback
/// [`Resampler`] (high quality), cut into [`WINDOW_SAMPLES`]-sample windows, the last one padded
/// with zeros. An empty document has none.
pub fn windows(doc: &DocState) -> Windows<'_> {
    let resampler = Resampler::new(doc.sample_rate(), SAMPLE_RATE, Quality::High);
    let out_total = resampler.out_frames(0.0, doc.len_frames() as f64);
    let total = usize::try_from(out_total.div_ceil(WINDOW_SAMPLES as u64)).unwrap_or(usize::MAX);
    Windows { doc, resampler, out_total, total, next: 0, failed: false }
}

impl Windows<'_> {
    /// How many windows the document makes in all (the ones already taken included).
    pub fn total(&self) -> usize {
        self.total
    }

    /// How many 16 kHz samples the whole document makes: the frames the window plan counts.
    pub fn samples(&self) -> u64 {
        self.out_total
    }

    /// The document's samples for the 16 kHz frame range `range`, padded with zeros to
    /// [`WINDOW_SAMPLES`] (or cut to it when the range is longer). Reads only the source frames
    /// the resampler's kernel touches.
    pub fn range(&self, range: Range<u64>) -> io::Result<Vec<f32>> {
        let start = range.start.min(self.out_total);
        let end = range.end.min(self.out_total).min(start.saturating_add(WINDOW_SAMPLES as u64));
        self.render(start, end)
    }

    fn make(&self, index: usize) -> io::Result<Window> {
        let n0 = index as u64 * WINDOW_SAMPLES as u64;
        let n_end = (n0 + WINDOW_SAMPLES as u64).min(self.out_total);
        let samples = self.render(n0, n_end)?;
        Ok(Window { index, offset: source_offset(n0, self.doc.sample_rate()), samples })
    }

    /// 16 kHz samples `n0..n_end` of the document, padded with zeros to [`WINDOW_SAMPLES`].
    fn render(&self, n0: u64, n_end: u64) -> io::Result<Vec<f32>> {
        let doc = self.doc;
        let mut samples = zeroed(WINDOW_SAMPLES)?;
        if n_end <= n0 {
            return Ok(samples);
        }
        let len = doc.len_frames();
        let ratio = self.resampler.ratio();
        let hw = self.resampler.half_width();
        // The source frames the kernel touches for outputs n0..n_end.
        let x_first = n0 as f64 * ratio;
        let x_last = (n_end - 1) as f64 * ratio;
        let lo = ((x_first - hw).floor().max(0.0) as u64).min(len);
        let hi = ((x_last + hw).ceil().max(0.0) as u64).saturating_add(1).min(len);
        let mono = read_mono(doc, lo, hi)?;
        for (slot, n) in samples.iter_mut().zip(n0..n_end) {
            let x = n as f64 * ratio - lo as f64;
            *slot = self.resampler.sample_with(x, |k| usize::try_from(k).ok().and_then(|i| mono.get(i)).copied().unwrap_or(0.0));
        }
        Ok(samples)
    }
}

/// The source frame 16 kHz sample `n` falls on, rounded down.
fn source_offset(n: u64, rate: u32) -> u64 {
    u64::try_from(u128::from(n) * u128::from(rate) / u128::from(SAMPLE_RATE)).unwrap_or(u64::MAX)
}

fn zeroed(n: usize) -> io::Result<Vec<f32>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| io::Error::new(io::ErrorKind::OutOfMemory, "no memory for a transcription window"))?;
    v.resize(n, 0.0);
    Ok(v)
}

/// Source frames `lo..hi` of `doc`, every channel averaged.
fn read_mono(doc: &DocState, lo: u64, hi: u64) -> io::Result<Vec<f32>> {
    let n = usize::try_from(hi.saturating_sub(lo)).map_err(|_| io::Error::other("transcription window too long"))?;
    let mut mono = zeroed(n)?;
    let channels = doc.channel_count().max(1);
    let gain = 1.0 / channels as f32;
    let mut buf = vec![0.0f32; READ_CHUNK.min(n.max(1))];
    for ch in 0..doc.channel_count() {
        let mut done = 0usize;
        while done < n {
            let want = (n - done).min(buf.len());
            let got = doc.read(ch, lo + done as u64, &mut buf[..want])?;
            if got < want {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the document ended early"));
            }
            for (m, v) in mono[done..done + want].iter_mut().zip(&buf[..want]) {
                *m += v * gain;
            }
            done += want;
        }
    }
    Ok(mono)
}

impl Iterator for Windows<'_> {
    type Item = io::Result<Window>;

    fn next(&mut self) -> Option<io::Result<Window>> {
        if self.failed || self.next >= self.total {
            return None;
        }
        let index = self.next;
        self.next += 1;
        let w = self.make(index);
        self.failed = w.is_err();
        Some(w)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = if self.failed { 0 } else { self.total - self.next };
        (0, Some(left))
    }
}
