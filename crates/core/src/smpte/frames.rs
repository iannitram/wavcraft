//! Sample-to-frame arithmetic and timecode frame boundary snapping.

use super::SmpteRate;

impl SmpteRate {
    /// The timecode frame holding sample frame `sample` at `rate` Hz (0 for a rate of 0).
    pub fn frame_number(self, sample: usize, rate: u32) -> u64 {
        if rate == 0 {
            return 0;
        }
        let (num, den) = self.ratio();
        (sample as u128 * num as u128 / (den as u128 * u128::from(rate))) as u64
    }

    /// The first sample frame of timecode frame `n` at `rate` Hz.
    pub fn first_sample(self, n: u64, rate: u32) -> u64 {
        let (num, den) = self.ratio();
        let top = n as u128 * den as u128 * u128::from(rate);
        top.div_ceil(num as u128).min(u128::from(u64::MAX)) as u64
    }

    /// Snap `sample` to the nearest timecode frame boundary at `rate` Hz (a tie goes to the later
    /// one), kept at or below `total`.
    pub fn snap(self, sample: usize, rate: u32, total: usize) -> usize {
        if rate == 0 {
            return sample;
        }
        let n = self.frame_number(sample, rate);
        let (lo, hi) = (self.first_sample(n, rate), self.first_sample(n + 1, rate));
        let s = sample as u64;
        let pick = if hi.saturating_sub(s) <= s.saturating_sub(lo) { hi } else { lo };
        usize::try_from(pick).unwrap_or(sample).min(total)
    }
}
