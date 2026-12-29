//! Three-band Mastering Equalizer (Low Shelf, Peaking, High Shelf) in double precision.
//!
//! Shelf gain specifies the midpoint gain at the corner frequency (so the passband approaches
//! `2 * gain_db`), and shelf Q (`0.2..12`) maps linearly to RBJ shelf slope `S`, matching
//! observed Audition 2025 responses across `Q = 1, 6, 12`.

mod biquad;
mod design;

pub(super) use self::biquad::Biquad64;
pub(super) use self::design::{design_butterworth, design_peaking, design_shelf};
use super::params::{BandConfig, Settings};

/// Design one EQ band `(enabled, biquad)` for `kind` (`0` low shelf, `1` peak, `_` high shelf).
fn band_biquad(kind: u8, cfg: BandConfig, sample_rate: f64) -> (bool, Biquad64) {
    if !cfg.enabled || cfg.gain_db.abs() < 1e-6 {
        return (false, Biquad64::IDENTITY);
    }
    let bq = match kind {
        0 => design_shelf(false, cfg.freq_hz, cfg.gain_db, cfg.q, sample_rate),
        1 => design_peaking(cfg.freq_hz, cfg.gain_db, cfg.q, sample_rate),
        _ => design_shelf(true, cfg.freq_hz, cfg.gain_db, cfg.q, sample_rate),
    };
    (true, bq)
}

/// Three-band per-channel Mastering Equalizer processing stage.
pub(super) struct EqStage {
    active: [bool; 3],
    channels: Vec<[Biquad64; 3]>,
}

impl EqStage {
    /// Construct an EQ stage for `channels` at `sample_rate`.
    pub(super) fn new(s: &Settings, channels: usize, sample_rate: f64) -> Self {
        let (a0, b0) = band_biquad(0, s.low, sample_rate);
        let (a1, b1) = band_biquad(1, s.peak, sample_rate);
        let (a2, b2) = band_biquad(2, s.high, sample_rate);
        Self { active: [a0, a1, a2], channels: vec![[b0, b1, b2]; channels] }
    }

    /// Clear filter delay state for every channel and band.
    pub(super) fn reset(&mut self) {
        for ch in &mut self.channels {
            for bq in ch.iter_mut() {
                bq.reset();
            }
        }
    }

    /// Process one sample `x` on channel `ch`.
    #[inline]
    pub(super) fn process_sample(&mut self, ch: usize, mut x: f64) -> f64 {
        let Some(chain) = self.channels.get_mut(ch) else {
            return x;
        };
        for (on, bq) in self.active.iter().zip(chain.iter_mut()) {
            if *on {
                x = bq.process_sample(x);
            }
        }
        x
    }
}

/// Combined magnitude response (in dB) of the Mastering Equalizer at `hz`.
pub fn response_db(params: &[f64], hz: f64, sample_rate: f64) -> f64 {
    let s = Settings::from_params(params);
    let mut mag_sq = 1.0;
    for (kind, cfg) in [(0u8, s.low), (1u8, s.peak), (2u8, s.high)] {
        let (on, bq) = band_biquad(kind, cfg, sample_rate);
        if on {
            mag_sq *= bq.mag_sq(hz, sample_rate);
        }
    }
    10.0 * mag_sq.max(1e-12).log10()
}
