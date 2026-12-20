//! Eight-band successive echo feedback equalizer design and magnitude response helpers.

use soundcraft_dsp::biquad::{Biquad, FilterType};

use super::params::{EQ, EQ_HZ};

/// The width of a peaking band (an octave).
const EQ_Q: f32 = 1.41;

/// The repeat equalizer's sections at `rate` (Hz), skipping bands with 0 dB gain.
pub fn echo_eq(p: &[f64], rate: f32) -> Vec<Biquad> {
    let top = rate * 0.45;
    EQ_HZ
        .iter()
        .enumerate()
        .filter_map(|(k, hz)| {
            let g = p.get(EQ + k).copied().unwrap_or(0.0) as f32;
            if g == 0.0 {
                return None;
            }
            Some(if k + 1 == EQ_HZ.len() {
                Biquad::design(FilterType::HighShelf, (*hz as f32).min(top), 0.71, g, rate)
            } else {
                Biquad::design(FilterType::Peak, (*hz as f32).min(top), EQ_Q, g, rate)
            })
        })
        .collect()
}

/// The repeat equalizer's response in dB at `hz` (for the dialog).
pub fn echo_eq_db(p: &[f64], hz: f64, rate: f64) -> f64 {
    echo_eq(p, rate as f32).iter().map(|b| f64::from(b.magnitude_db(hz as f32, rate as f32))).sum()
}
