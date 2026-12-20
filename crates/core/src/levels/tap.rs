//! Audio-thread side of peak and energy level metering.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// The audio thread's side: the peak, the energy (sum of squares) and the frame count since the
/// window last looked, per channel.
#[derive(Debug, Default)]
pub struct LevelTap {
    /// Non-negative `f32` bits, which order the same as the numbers.
    peak: [AtomicU32; 2],
    /// Running sum of squares per channel since the last take, as non-negative `f32` bits.
    energy: [AtomicU32; 2],
    /// Running frame count per channel since the last take.
    frames: [AtomicU64; 2],
}

impl LevelTap {
    /// Record a magnitude for channel `ch` (0 or 1; others ignored). Lock-free; safe to call from
    /// the audio callback.
    pub fn record(&self, ch: usize, magnitude: f32) {
        if let Some(slot) = self.peak.get(ch)
            && magnitude.is_finite()
            && magnitude > 0.0
        {
            slot.fetch_max(magnitude.to_bits(), Ordering::Relaxed);
        }
    }

    /// The peaks since the last call, and start over.
    pub fn take(&self) -> [f32; 2] {
        [f32::from_bits(self.peak[0].swap(0, Ordering::Relaxed)), f32::from_bits(self.peak[1].swap(0, Ordering::Relaxed))]
    }

    /// Add a block's energy for channel `ch` (0 or 1; others ignored): the sum of squares of its
    /// samples and how many frames it covers. Ignored unless the sum is finite and not negative
    /// and the frame count is above zero. Lock-free; safe to call from the audio callback.
    pub fn record_energy(&self, ch: usize, sum_of_squares: f32, frames: u32) {
        if let (Some(energy), Some(count)) = (self.energy.get(ch), self.frames.get(ch))
            && sum_of_squares.is_finite()
            && sum_of_squares >= 0.0
            && frames > 0
        {
            // A compare-and-swap loop; the sum is only written if it stays finite. The frames
            // count only when the sum does, so a refused block adds neither.
            let added = energy.try_update(Ordering::Relaxed, Ordering::Relaxed, |bits| {
                let sum = f32::from_bits(bits) + sum_of_squares;
                sum.is_finite().then(|| sum.to_bits())
            });
            if added.is_ok() {
                count.fetch_add(u64::from(frames), Ordering::Relaxed);
            }
        }
    }

    /// The energy since the last call, as `(sum of squares, frames)` per channel, and start over.
    pub fn take_energy(&self) -> [(f32, u64); 2] {
        let e0 = self.energy[0].swap(0, Ordering::Relaxed);
        let e1 = self.energy[1].swap(0, Ordering::Relaxed);
        let f0 = self.frames[0].swap(0, Ordering::Relaxed);
        let f1 = self.frames[1].swap(0, Ordering::Relaxed);
        [(f32::from_bits(e0), f0), (f32::from_bits(e1), f1)]
    }
}
