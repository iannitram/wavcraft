//! Frequency spectrum representation, bin interpolation, peak detection, and TSV export.

use super::types::FLOOR_DB;

/// A peak found in a spectrum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peak {
    pub hz: f32,
    pub db: f32,
}

/// Level per bin, `fft_size / 2 + 1` bins from 0 Hz to Nyquist.
#[derive(Debug, Clone, PartialEq)]
pub struct Spectrum {
    pub sample_rate: u32,
    pub fft_size: usize,
    /// Which document channel each row of `channels` is.
    pub channel_ids: Vec<usize>,
    /// dB per bin, one row per analysed channel.
    pub channels: Vec<Vec<f32>>,
    /// dB of the channels' mean power.
    pub mean: Vec<f32>,
}

impl Spectrum {
    /// Return the number of one-sided frequency bins (`fft_size / 2 + 1`, from DC to Nyquist).
    pub fn bins(&self) -> usize {
        self.fft_size / 2 + 1
    }

    /// Return the frequency spacing in Hz between adjacent FFT bins.
    pub fn bin_hz(&self) -> f32 {
        self.sample_rate as f32 / self.fft_size as f32
    }

    /// The frequency of bin `bin`.
    pub fn hz_of(&self, bin: usize) -> f32 {
        bin as f32 * self.bin_hz()
    }

    /// The level at `hz` (linear between bins).
    pub fn level_at(row: &[f32], bin_hz: f32, hz: f32) -> f32 {
        if row.is_empty() {
            return FLOOR_DB;
        }
        let x = (hz / bin_hz).clamp(0.0, (row.len() - 1) as f32);
        let i = (x.floor() as usize).min(row.len() - 1);
        let j = (i + 1).min(row.len() - 1);
        let t = x - i as f32;
        row[i] * (1.0 - t) + row[j] * t
    }

    /// The loudest peak of row `row` (an index into `channels`) between `lo` and `hi` Hz, its
    /// frequency and level refined by a parabola through the bin and its neighbours.
    pub fn peak(&self, row: usize, lo: f32, hi: f32) -> Option<Peak> {
        peak_in(self.channels.get(row)?, self.bin_hz(), lo, hi)
    }

    /// [`Spectrum::peak`] of the channel mean.
    pub fn mean_peak(&self, lo: f32, hi: f32) -> Option<Peak> {
        peak_in(&self.mean, self.bin_hz(), lo, hi)
    }

    /// Tab-separated `Hz\tdB` lines, one block per channel (and a mean block when there is more
    /// than one channel), for pasting into a spreadsheet.
    pub fn graph_data(&self) -> String {
        let mut out = String::new();
        let mut block = |title: String, row: &[f32]| {
            out.push_str(&title);
            out.push_str("\nHz\tdB\n");
            for (b, v) in row.iter().enumerate() {
                out.push_str(&format!("{:.1}\t{:.2}\n", b as f32 * self.sample_rate as f32 / self.fft_size as f32, v));
            }
        };
        for (row, id) in self.channels.iter().zip(&self.channel_ids) {
            block(format!("Channel {}", id + 1), row);
        }
        if self.channels.len() > 1 {
            block("Mean".to_string(), &self.mean);
        }
        out
    }
}

/// Find the loudest bin in `row` within `lo..=hi` Hz and refine its frequency and dB level via parabolic interpolation.
fn peak_in(row: &[f32], bin_hz: f32, lo: f32, hi: f32) -> Option<Peak> {
    if row.is_empty() {
        return None;
    }
    let first = ((lo / bin_hz).ceil().max(0.0)) as usize;
    let last = ((hi / bin_hz).floor() as usize).min(row.len() - 1);
    if first > last {
        return None;
    }
    let (mut best, mut best_db) = (first, f32::MIN);
    for (i, &v) in row.iter().enumerate().take(last + 1).skip(first) {
        if v > best_db {
            best = i;
            best_db = v;
        }
    }
    // A parabola through the bin and its neighbours (in dB), when it has both.
    if best > 0 && best + 1 < row.len() {
        let (a, b, c) = (row[best - 1], row[best], row[best + 1]);
        let denom = a - 2.0 * b + c;
        // Require a strictly negative second difference (concave local maximum) before quadratic interpolation.
        if denom < -1e-6 {
            let d = (0.5 * (a - c) / denom).clamp(-0.5, 0.5);
            return Some(Peak { hz: (best as f32 + d) * bin_hz, db: b - 0.25 * (a - c) * d });
        }
    }
    Some(Peak { hz: best as f32 * bin_hz, db: best_db })
}
