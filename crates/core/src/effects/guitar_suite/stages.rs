//! Stage design and waveshaping helpers for Guitar Suite (filter, distortion, and amplifier box).

use soundcraft_dsp::biquad::{Biquad, FilterType};

use super::amp_fits::{AMP_FITS, AMP_PEAKS};

/// The vowel formants (Hz) of the Talkbox filters.
const VOWELS: [[f32; 3]; 5] =
    [[800.0, 1150.0, 2900.0], [400.0, 1600.0, 2700.0], [300.0, 2300.0, 3000.0], [450.0, 800.0, 2830.0], [325.0, 700.0, 2530.0]];

/// The distortion curve `kind` (0 Garage Fuzz, 1 Smooth Overdrive, 2 Straight Fuzz) at `amount`
/// percent: (small-signal gain, ceiling).
pub fn distortion_curve(kind: usize, amount: f64) -> (f64, f64) {
    let a = amount.clamp(0.0, 100.0) / 50.0;
    let (g50_db, p, c50, c100): (f64, f64, f64, f64) = match kind {
        1 => (15.28, 1.40, 0.193, 0.199),
        2 => (18.25, 1.29, 0.207, 0.108),
        _ => (13.05, 1.32, 0.316, 0.316),
    };
    let gain = 10f64.powf(g50_db * a.powf(p) / 20.0);
    let ceiling = if a <= 1.0 { c50 + (1.0 - a) * (c50 - c100).max(0.0) } else { c50 + (a - 1.0) * (c100 - c50) };
    (gain, ceiling.max(0.01))
}

/// Evaluates the memoryless, odd-symmetric waveshaper for sample `x` with linear `gain` and output `ceiling`.
///
/// `kind` selects `1` Smooth Overdrive (exponential saturation), `2` Straight Fuzz (hard clip), or
/// default `0` Garage Fuzz (`tanh` soft clip); output magnitude is bounded by `ceiling`.
pub(super) fn distort(kind: usize, x: f64, gain: f64, ceiling: f64) -> f64 {
    match kind {
        1 => x.signum() * (1.0 - (-gain * x.abs() / ceiling).exp()) * ceiling,
        2 => (gain * x).clamp(-ceiling, ceiling),
        _ => ceiling * (gain * x / ceiling).tanh(),
    }
}

/// Designs the resonant (`Retro` / `Rez`) or vowel-formant (`Talkbox`) biquad cascade and its output gain.
pub(super) fn design_filter(kind: usize, ty: usize, hz: f32, res: f32, sr: f32) -> (Vec<Biquad>, f32) {
    // Keep all biquad frequencies below 0.45 * Nyquist*2 to prevent bilinear warping instability.
    let top = sr * 0.45;
    match kind {
        0 | 1 => {
            let q = if kind == 0 { 0.7 + 6.0 * res } else { 0.7 + 14.0 * res };
            let ft = [FilterType::LowPass, FilterType::HighPass, FilterType::BandPass][ty];
            let sections = if kind == 0 { 1 } else { 2 };
            let biquads = (0..sections).map(|_| Biquad::design(ft, hz.min(top), q, 0.0, sr)).collect();
            (biquads, 1.0)
        }
        _ => {
            // Scale vowel formant frequencies around 1000 Hz and trim output by 0.6 to offset peak boost.
            let scale = hz / 1000.0;
            let q = 4.0 + 16.0 * res;
            let biquads = VOWELS[kind - 2]
                .iter()
                .enumerate()
                .map(|(k, f)| Biquad::design(FilterType::Peak, (f * scale).clamp(40.0, top), q, [18.0, 14.0, 10.0][k], sr))
                .collect();
            (biquads, 0.6)
        }
    }
}

/// Designs the fitted speaker-cabinet biquad cascade and linear output gain for `box_index`.
pub(super) fn design_amp(box_index: usize, sr: f32) -> (Vec<Biquad>, f32) {
    // Keep all biquad frequencies below 0.45 * Nyquist*2 to prevent bilinear warping instability.
    let top = sr * 0.45;
    let fit = &AMP_FITS[box_index];
    let mut v = vec![
        Biquad::design(FilterType::HighPass, (fit[1] as f32).min(top), fit[2] as f32, 0.0, sr),
        Biquad::design(FilterType::LowPass, (fit[3] as f32).min(top), fit[4] as f32, 0.0, sr),
    ];
    for k in 0..AMP_PEAKS {
        let (f, q, g) = (fit[5 + 3 * k] as f32, fit[6 + 3 * k] as f32, fit[7 + 3 * k] as f32);
        if f < top {
            v.push(Biquad::design(FilterType::Peak, f, q, g, sr));
        }
    }
    (v, 10f32.powf(fit[0] as f32 / 20.0))
}
