//! Mastering Widener: Linkwitz-Riley 4th-order (2000 Hz) M/S stereo width processor.
//!
//! Leaves the Mid channel untouched and scales only the high-frequency band of the Side channel
//! by `1 + amount / 100`, matching Audition 2025's measured side response across `-100..+100 %`.

use super::eq::{Biquad64, design_butterworth};

const CROSSOVER_HZ: f64 = 2000.0;

pub(super) struct WidenerStage {
    active: bool,
    high_scale: f64,
    lp1: Biquad64,
    lp2: Biquad64,
    hp1: Biquad64,
    hp2: Biquad64,
}

impl WidenerStage {
    pub(super) fn new(amount_pct: f64, channels: usize, sample_rate: f64) -> Self {
        let w = (amount_pct / 100.0).clamp(-1.0, 1.0);
        let active = channels >= 2 && w.abs() > 1e-9;
        let lp = design_butterworth(false, CROSSOVER_HZ, sample_rate);
        let hp = design_butterworth(true, CROSSOVER_HZ, sample_rate);
        Self { active, high_scale: 1.0 + w, lp1: lp, lp2: lp, hp1: hp, hp2: hp }
    }

    pub(super) fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    #[inline]
    pub(super) fn process_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        if !self.active {
            return (left, right);
        }
        let mid = 0.5 * (left + right);
        let side = 0.5 * (left - right);
        let s_low = self.lp2.process_sample(self.lp1.process_sample(side));
        let s_high = self.hp2.process_sample(self.hp1.process_sample(side));
        let side_out = s_low + self.high_scale * s_high;
        (mid + side_out, mid - side_out)
    }
}
