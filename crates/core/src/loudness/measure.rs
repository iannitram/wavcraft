use std::io;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::doc::DocState;

use super::meter::{BlockMeter, range_of};

/// The result of [`measure`]. Levels with nothing to measure (silence, or a range too short for
/// a 400 ms block) are `f64::NEG_INFINITY`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loudness {
    /// Frames measured.
    pub frames: u64,
    /// Gated integrated loudness, LUFS.
    pub integrated_lufs: f64,
    /// Loudness range, LU (0 when there are fewer than 3 s to measure).
    pub range_lu: f64,
    /// Highest 4x-oversampled peak, dBTP.
    pub true_peak_dbtp: f64,
    /// Highest sample magnitude over every channel, dBFS.
    pub sample_peak_dbfs: f64,
    /// Highest momentary (400 ms) loudness, LUFS.
    pub max_momentary_lufs: f64,
}

impl Loudness {
    /// One line of `key=value` pairs, for the control channel and logs.
    pub fn line(&self) -> String {
        format!(
            "frames={} integrated={} range={:.2} true_peak={} sample_peak={} max_momentary={}",
            self.frames,
            fmt_db(self.integrated_lufs),
            self.range_lu,
            fmt_db(self.true_peak_dbtp),
            fmt_db(self.sample_peak_dbfs),
            fmt_db(self.max_momentary_lufs)
        )
    }
}

fn fmt_db(v: f64) -> String {
    if v.is_finite() { format!("{v:.2}") } else { "-inf".to_string() }
}

/// What the meter reports for "nothing" (soundcraft-dsp's `MIN_DB`) and below, as minus infinity.
fn level(v: f32) -> f64 {
    if v.is_finite() && v > -143.0 { f64::from(v) } else { f64::NEG_INFINITY }
}

/// Measure `range` (frames; clamped to the document) of `doc`. `cancel` stops it early with
/// `ErrorKind::Interrupted`; `progress` is called with the fraction done after each second or so.
pub fn measure(doc: &DocState, range: Range<u64>, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> io::Result<Loudness> {
    let len = doc.len_frames();
    let (start, end) = (range.start.min(len), range.end.min(len).max(range.start.min(len)));
    let channels = doc.channel_count();
    let rate = doc.sample_rate().max(1);
    let mut meter = BlockMeter::new(rate, channels);
    // One call per 100 ms sub-block, so a short-term reading can be taken after each.
    let block = meter.block();
    let mut planar: Vec<Vec<f32>> = vec![vec![0.0; block]; channels];
    let (mut short_term, mut sample_peak) = (Vec::<f32>::new(), 0.0f32);
    let mut at = start;
    let mut last_report = 0u64;
    while at < end {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        let want = usize::try_from(end - at).unwrap_or(usize::MAX).min(block);
        for ch in &mut planar {
            ch.resize(want, 0.0);
        }
        let mut bufs: Vec<&mut [f32]> = planar.iter_mut().map(Vec::as_mut_slice).collect();
        let got = doc.read_frames(at, &mut bufs)?;
        if got == 0 {
            break;
        }
        for ch in &planar {
            sample_peak = ch.iter().take(got).filter(|v| v.is_finite()).fold(sample_peak, |m, v| m.max(v.abs()));
        }
        short_term.extend(meter.process(&planar, got));
        at += got as u64;
        if at - last_report >= u64::from(rate) * 5 {
            last_report = at;
            progress((at - start) as f64 / (end - start).max(1) as f64);
        }
    }
    progress(1.0);
    let meter = meter.meter;
    Ok(Loudness {
        frames: at - start,
        integrated_lufs: level(meter.integrated_lufs()),
        range_lu: range_of(&short_term),
        true_peak_dbtp: level(meter.true_peak_db()),
        sample_peak_dbfs: if sample_peak > 0.0 { 20.0 * f64::from(sample_peak).log10() } else { f64::NEG_INFINITY },
        max_momentary_lufs: level(meter.max_momentary_lufs()),
    })
}
