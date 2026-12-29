//! Mastering Exciter: parallel high-frequency harmonic excitation with three modes:
//! - `Retro` (0): odd-harmonic saturation plus a subtle broadband lift.
//! - `Tape` (1): clean lows with bright high-frequency soft saturation above ~3 kHz.
//! - `Tube` (2): asymmetric even+odd saturation with a gentle low-mid trim.

use super::eq::{Biquad64, design_butterworth};

const RETRO: usize = 0;
const TAPE: usize = 1;
const TUBE: usize = 2;

#[derive(Clone)]
struct ChannelExciter {
    pre_hp: Biquad64,
    post_hp: Biquad64,
}

impl ChannelExciter {
    fn new(pre_hz: f64, post_hz: f64, sample_rate: f64) -> Self {
        Self { pre_hp: design_butterworth(true, pre_hz, sample_rate), post_hp: design_butterworth(true, post_hz, sample_rate) }
    }

    fn reset(&mut self) {
        self.pre_hp.reset();
        self.post_hp.reset();
    }
}

pub(super) struct ExciterStage {
    active: bool,
    mode: usize,
    dry_gain: f64,
    wet_gain: f64,
    drive: f64,
    channels: Vec<ChannelExciter>,
}

impl ExciterStage {
    pub(super) fn new(mode: usize, amount_pct: f64, channels: usize, sample_rate: f64) -> Self {
        let a = (amount_pct / 100.0).clamp(0.0, 1.0);
        let active = a > 1e-6;
        let mode = mode.min(TUBE);
        let (pre_hz, post_hz, dry_gain, wet_gain, drive) = match mode {
            RETRO => (2600.0, 1800.0, 1.0 + 0.25 * a, 2.8 * a, 1.0 + 2.5 * a),
            TAPE => (3200.0, 2200.0, 1.0, 3.0 * a, 1.0 + 1.5 * a),
            _ => (2800.0, 1900.0, 10f64.powf((-0.7 * a) / 20.0), 3.2 * a, 1.0 + 2.0 * a),
        };
        let ch = ChannelExciter::new(pre_hz, post_hz, sample_rate);
        Self { active, mode, dry_gain, wet_gain, drive, channels: vec![ch; channels] }
    }

    pub(super) fn reset(&mut self) {
        for ch in &mut self.channels {
            ch.reset();
        }
    }

    #[inline]
    pub(super) fn process_sample(&mut self, ch: usize, x: f64) -> f64 {
        if !self.active {
            return x;
        }
        let Some(st) = self.channels.get_mut(ch) else {
            return x;
        };
        let hf = st.pre_hp.process_sample(x);
        let shaped = match self.mode {
            // Pure odd symmetry: generates H3, H5, ... with zero even harmonics.
            RETRO => (self.drive * hf).tanh() / self.drive,
            // Smooth tape-style algebraic saturation: gentle odd harmonics on highs.
            TAPE => {
                let d = self.drive * hf;
                hf / (1.0 + d * d).sqrt()
            }
            // Asymmetric tube transfer: generates both even (H2) and odd (H3) harmonics.
            _ => {
                let d = self.drive * hf;
                (d + 0.35 * d * d).tanh() / self.drive
            }
        };
        let clean = st.post_hp.process_sample(shaped);
        self.dry_gain * x + self.wet_gain * clean
    }
}
