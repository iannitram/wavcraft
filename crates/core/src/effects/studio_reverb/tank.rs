//! Per-channel Studio Reverb tank: onset delay, band-limiting, multi-tap early reflections,
//! damped parallel combs, and variable-diffusion allpass stages.

mod filters;
mod tail;

use self::filters::{Biquad64, DelayTapLine};
use self::tail::{Allpass, DampedComb};
use super::params::Settings;

/// Eight comb offsets (samples at 48 kHz) added to the Room Size onset delay so comb 0 lands
/// directly on Audition's measured onset (`1500` samples at Room Size 70, `2000` at 90).
const COMB_OFFSETS_48K: [usize; 8] = [0, 73, 163, 251, 331, 419, 509, 599];
/// Four prime allpass lengths at 48 kHz for variable Diffusion.
const AP_48K: [usize; 4] = [227, 347, 463, 593];

/// Scale a 48 kHz delay length by `scale` and sample rate `sr`.
fn scale_len(samples_48k: usize, scale: f64, sr: f64) -> usize {
    ((samples_48k as f64 * scale * (sr / 48_000.0)).round() as usize).max(1)
}

/// One independent channel reverb tank.
pub(super) struct ReverbTank {
    hp: Biquad64,
    lp: Biquad64,
    er_line: DelayTapLine,
    combs: [DampedComb; 8],
    allpasses: [Allpass; 4],
    er_mix: f64,
    late_mix: f64,
}

/// Onset delay in samples as a function of Room Size (`1..100`), matching Audition 2025's
/// measured `31.25 ms` (1500 samples) at Room Size 70 and `41.67 ms` (2000 samples) at 90.
pub(super) fn onset_samples(room_size: f64, sr: f64) -> usize {
    let onset_ms = ((room_size - 10.0).max(0.0) * (25.0 / 48.0)).max(5.0);
    ((onset_ms * 0.001 * sr).round() as usize).max(1)
}

impl ReverbTank {
    /// Construct one channel tank from `s`, channel spread index `ch_offset`, and sample rate `sr`.
    pub(super) fn new(s: &Settings, ch_offset: usize, sr: f64) -> Self {
        let hp = if s.low_cut_hz > 20.5 { Biquad64::butterworth(true, s.low_cut_hz, sr) } else { Biquad64::BYPASS };
        let lp = if s.high_cut_hz < 19_999.5 { Biquad64::butterworth(false, s.high_cut_hz, sr) } else { Biquad64::BYPASS };
        let room_frac = (s.room_size / 100.0).clamp(0.01, 1.0);
        let room_scale = 0.55 + 0.65 * room_frac;
        let onset = onset_samples(s.room_size, sr);
        let decay_s = s.decay_ms * 0.001;
        let damp = (s.damping / 100.0).clamp(0.0, 1.0);
        let diff_gain = 0.68 * (s.diffusion / 100.0).clamp(0.0, 1.0);
        // Subtle per-channel prime offset on combs 1..8 keeps independent L/R tanks naturally
        // decorrelated while keeping comb 0 pinned to the exact Room Size onset.
        let spread = (ch_offset % 4) * 19;
        let mut combs_idx = 0usize;
        let combs = COMB_OFFSETS_48K.map(|off| {
            let extra = if combs_idx == 0 { 0 } else { scale_len(off + spread, room_scale, sr) };
            combs_idx += 1;
            DampedComb::new(onset + extra, decay_s, damp, sr)
        });
        let allpasses = AP_48K.map(|n| Allpass::new(scale_len(n + spread / 2, room_scale, sr), diff_gain));
        let er_frac = (s.early_reflections / 100.0).clamp(0.0, 1.0);
        // Raising Early Reflections from 0 % to 100 % lifts early + fed wet energy by ~12 dB,
        // matching the measured Studio Reverb response.
        Self { hp, lp, er_line: DelayTapLine::new(onset, room_scale, sr), combs, allpasses, er_mix: 0.72 * er_frac, late_mix: 0.20 + 0.55 * er_frac }
    }

    /// Clear all filter and delay-line states inside this tank.
    pub(super) fn reset(&mut self) {
        self.hp.reset();
        self.lp.reset();
        self.er_line.reset();
        for c in &mut self.combs {
            c.reset();
        }
        for ap in &mut self.allpasses {
            ap.reset();
        }
    }

    /// Process one mono sample and return the wet tank output.
    #[inline]
    pub(super) fn process(&mut self, x: f64) -> f64 {
        let band = self.lp.process(self.hp.process(x));
        let er = self.er_line.push_and_read(band);
        // Feed band directly into the combs (whose shortest length equals the Room Size onset)
        // plus early reflections so the first wet sample lands right on the measured onset.
        let feed = band + 0.45 * self.er_mix * er;
        let mut late = 0.0;
        for c in &mut self.combs {
            late += c.process(feed);
        }
        late *= 0.125;
        for ap in &mut self.allpasses {
            late = ap.process(late);
        }
        self.er_mix * er + self.late_mix * late
    }
}
