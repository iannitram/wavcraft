//! Lock-free input sample tap for the audio callback and window meter.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use crate::levels::LevelTap;

use super::{CLIP_LEVEL, InputStats};

/// The input callback writes here; the window reads.
#[derive(Debug, Default)]
pub struct InputTap {
    /// Per-channel peaks since the window last looked (the meter bars).
    levels: LevelTap,
    /// The largest magnitude since the last [`InputTap::reset_stats`], `f32` bits.
    peak_all: AtomicU32,
    /// Sum of squares of every sample since then, `f64` bits.
    sum_sq: AtomicU64,
    /// Samples counted, and how many were at or above [`CLIP_LEVEL`].
    samples: AtomicU64,
    clips: AtomicU64,
}

impl InputTap {
    /// Take in one callback's samples (interleaved, `channels` per frame; the first two channels
    /// are metered, a mono input shows on both). Lock-free and allocation-free.
    pub fn feed(&self, samples: impl Iterator<Item = f32>, channels: usize) {
        let channels = channels.max(1);
        let (mut peak, mut peak_all, mut sum_sq, mut n, mut clips) = ([0.0f32; 2], 0.0f32, 0.0f64, 0u64, 0u64);
        for (i, s) in samples.enumerate() {
            let m = if s.is_finite() { s.abs() } else { 0.0 };
            let ch = i % channels;
            if ch < 2 {
                peak[ch] = peak[ch].max(m);
            }
            peak_all = peak_all.max(m);
            sum_sq += f64::from(m) * f64::from(m);
            n += 1;
            clips += u64::from(m >= CLIP_LEVEL);
        }
        if channels == 1 {
            peak[1] = peak[0];
        }
        self.levels.record(0, peak[0]);
        self.levels.record(1, peak[1]);
        if n == 0 {
            return;
        }
        self.peak_all.fetch_max(peak_all.to_bits(), Ordering::Relaxed);
        let mut cur = self.sum_sq.load(Ordering::Relaxed);
        while let Err(seen) = self.sum_sq.compare_exchange_weak(cur, (f64::from_bits(cur) + sum_sq).to_bits(), Ordering::Relaxed, Ordering::Relaxed) {
            cur = seen;
        }
        self.samples.fetch_add(n, Ordering::Relaxed);
        self.clips.fetch_add(clips, Ordering::Relaxed);
    }

    /// The peaks per channel since the last call (linear), and start over.
    pub fn take_peaks(&self) -> [f32; 2] {
        self.levels.take()
    }

    /// Start a new run of totals (the mic check's start).
    pub fn reset_stats(&self) {
        self.peak_all.store(0, Ordering::Relaxed);
        self.sum_sq.store(0f64.to_bits(), Ordering::Relaxed);
        self.samples.store(0, Ordering::Relaxed);
        self.clips.store(0, Ordering::Relaxed);
    }

    /// The totals since [`InputTap::reset_stats`].
    pub fn stats(&self) -> InputStats {
        let n = self.samples.load(Ordering::Relaxed);
        let rms = if n == 0 { 0.0 } else { (f64::from_bits(self.sum_sq.load(Ordering::Relaxed)) / n as f64).sqrt() as f32 };
        InputStats { peak: f32::from_bits(self.peak_all.load(Ordering::Relaxed)), rms, samples: n, clips: self.clips.load(Ordering::Relaxed) }
    }
}
