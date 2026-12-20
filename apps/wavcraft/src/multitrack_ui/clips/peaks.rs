//! Per-source amplitude peak cache and clip waveform rendering.

use egui::{Rect, Stroke, pos2};
use wavcraft_core::multitrack::soundcraft_model::SourceId;

use crate::theme;

use super::super::state::{MtView, PEAK_BINS_PER_SEC};

fn brighten_wave(c: egui::Color32) -> egui::Color32 {
    let lift = |v: u8| ((f32::from(v) * 1.25 + 32.0).clamp(0.0, 255.0)) as u8;
    theme::rgb(lift(c.r()), lift(c.g()), lift(c.b()))
}

/// Cached min/max amplitude peaks per channel for one loaded clip source, for fast clip waveform drawing.
pub(in crate::multitrack_ui) struct SourcePeaks {
    pub(super) channels: usize,
    pub(super) frames: usize,
    pub(super) sample_rate: u32,
    pub(super) bins_per_sec: f32,
    pub(super) peaks: Vec<Vec<(f32, f32)>>,
}

impl SourcePeaks {
    fn build(buf: &wavcraft_core::multitrack::ModelBuffer) -> SourcePeaks {
        let channels = buf.channels.len();
        let frames = buf.frames();
        let rate = buf.sample_rate.max(1);
        let frames_per_bin = ((rate as f32 / PEAK_BINS_PER_SEC).round() as usize).max(1);
        let bin_count = frames.div_ceil(frames_per_bin);
        let mut peaks = Vec::with_capacity(channels);
        for ch in &buf.channels {
            let mut row = Vec::with_capacity(bin_count);
            for chunk in ch.chunks(frames_per_bin) {
                let (mut lo, mut hi) = (0.0f32, 0.0f32);
                for &s in chunk {
                    lo = lo.min(s);
                    hi = hi.max(s);
                }
                row.push((lo, hi));
            }
            peaks.push(row);
        }
        SourcePeaks { channels, frames, sample_rate: rate, bins_per_sec: rate as f32 / frames_per_bin as f32, peaks }
    }
}

/// The linear amplitude scale for a clip's gain in dB. A non-finite gain falls back to unity so a
/// corrupt or truncated value cannot turn the waveform geometry into NaN.
pub(super) fn clip_gain_scale(gain_db: f32) -> f32 {
    if !gain_db.is_finite() {
        return 1.0;
    }
    10.0f32.powf(gain_db / 20.0).clamp(0.0, 8.0)
}

/// Draw one clip's waveform. Returns early when the body is too small, the clip has no peaks, or
/// the clip length is not positive.
pub(super) fn draw_clip_waveform(
    p: &egui::Painter,
    body: Rect,
    peaks: &SourcePeaks,
    offset_samples: i64,
    length_samples: i64,
    gain_db: f32,
    colour: egui::Color32,
) {
    if body.width() < 2.0 || body.height() < 6.0 || peaks.peaks.is_empty() || length_samples <= 0 {
        return;
    }
    let ch_count = peaks.peaks.len().min(2);
    let lane_h = body.height() / ch_count as f32;
    let gain = clip_gain_scale(gain_db);
    let rate = f64::from(peaks.sample_rate.max(1));
    let start_sec = (offset_samples.max(0) as f64) / rate;
    let dur_sec = (length_samples as f64) / rate;
    let cols = (body.width().ceil() as usize).clamp(1, 2400);
    let col_w = body.width() / cols as f32;
    let wave_col = brighten_wave(colour);
    let mid_col = theme::with_alpha(colour, 90);
    for (ci, row) in peaks.peaks.iter().take(ch_count).enumerate() {
        if row.is_empty() {
            continue;
        }
        let top = body.top() + ci as f32 * lane_h;
        let mid = top + lane_h * 0.5;
        let half = (lane_h * 0.5 - 1.5).max(1.0);
        p.line_segment([pos2(body.left(), mid), pos2(body.right(), mid)], Stroke::new(1.0, mid_col));
        for col in 0..cols {
            let t0 = start_sec + dur_sec * (col as f64 / cols as f64);
            let t1 = start_sec + dur_sec * ((col + 1) as f64 / cols as f64);
            let b0 = ((t0 * f64::from(peaks.bins_per_sec)).floor() as usize).min(row.len() - 1);
            let b1 = ((t1 * f64::from(peaks.bins_per_sec)).ceil() as usize).clamp(b0 + 1, row.len());
            let (mut lo, mut hi) = (0.0f32, 0.0f32);
            for &(a, b) in &row[b0..b1] {
                lo = lo.min(a);
                hi = hi.max(b);
            }
            let y_top = mid - (hi * gain).clamp(-1.0, 1.0) * half;
            let y_bot = mid - (lo * gain).clamp(-1.0, 1.0) * half;
            let x = body.left() + (col as f32 + 0.5) * col_w;
            if (y_bot - y_top).abs() < 0.75 {
                p.line_segment([pos2(x, mid - 0.5), pos2(x, mid + 0.5)], Stroke::new(col_w.max(1.0), wave_col));
            } else {
                p.line_segment([pos2(x, y_top), pos2(x, y_bot)], Stroke::new(col_w.max(1.0), wave_col));
            }
        }
    }
}

impl MtView {
    pub(in crate::multitrack_ui) fn ensure_peaks(&mut self, source: SourceId) {
        let Some(mt) = &self.mt else { return };
        let Some(loaded) = mt.session.pool.get(source) else { return };
        let stale = self.peak_cache.get(&source).is_none_or(|p| p.frames != loaded.buffer.frames() || p.channels != loaded.buffer.channels.len());
        if stale {
            self.peak_cache.insert(source, SourcePeaks::build(&loaded.buffer));
        }
    }
}
