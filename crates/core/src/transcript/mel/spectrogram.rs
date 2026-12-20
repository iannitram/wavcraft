//! Whisper log-mel spectrogram computation for 30-second 16 kHz audio windows.

use super::filterbank::filterbank;
use super::{HOP, MEL_FRAMES, N_FFT, N_MELS, WINDOW_SAMPLES};

/// Whisper's log-mel input for one 30-second window of 16 kHz audio: `samples` is padded with
/// zeros or cut to [`WINDOW_SAMPLES`], then
///
/// 1. a short-time Fourier transform with a periodic Hann window of [`N_FFT`] samples every
///    [`HOP`] samples, the signal reflected by `N_FFT / 2` at each end so frame `t` is centred on
///    sample `t * HOP`; the last frame is dropped, leaving [`MEL_FRAMES`];
/// 2. the power of each bin through the [`N_MELS`] Slaney filters;
/// 3. `log10` of each value, floored at `1e-10`, then raised to at least the window's largest
///    value less 8, and mapped by `(v + 4) / 4`.
///
/// Returns [`MEL_FRAMES`] frames of [`N_MELS`] values, in time order.
pub fn log_mel(samples: &[f32]) -> Vec<[f32; N_MELS]> {
    let half = N_FFT / 2;
    let x = |i: usize| -> f64 { samples.get(i).map_or(0.0, |v| f64::from(*v)) };
    // Index `j` of the reflect-padded signal (length WINDOW_SAMPLES + N_FFT).
    let padded = |j: usize| -> f64 {
        if j < half {
            x(half - j)
        } else if j - half < WINDOW_SAMPLES {
            x(j - half)
        } else {
            let back = j - half - WINDOW_SAMPLES; // 0 for the first sample past the end
            x(WINDOW_SAMPLES - 2 - back)
        }
    };
    let hann: Vec<f64> = (0..N_FFT).map(|n| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * n as f64 / N_FFT as f64).cos()).collect();
    let bank = filterbank();
    let fft = rustfft::FftPlanner::<f64>::new().plan_fft_forward(N_FFT);
    let mut buf = vec![rustfft::num_complex::Complex::new(0.0, 0.0); N_FFT];
    let mut scratch = vec![rustfft::num_complex::Complex::new(0.0, 0.0); fft.get_inplace_scratch_len()];
    let mut power = vec![0.0f64; half + 1];
    let mut out = vec![[0.0f32; N_MELS]; MEL_FRAMES];
    let mut max = f64::NEG_INFINITY;
    for (t, frame) in out.iter_mut().enumerate() {
        for (n, (c, w)) in buf.iter_mut().zip(&hann).enumerate() {
            *c = rustfft::num_complex::Complex::new(padded(t * HOP + n) * w, 0.0);
        }
        fft.process_with_scratch(&mut buf, &mut scratch);
        for (p, c) in power.iter_mut().zip(&buf) {
            *p = c.norm_sqr();
        }
        for (slot, row) in frame.iter_mut().zip(&bank) {
            let e: f64 = row.iter().zip(&power).map(|(w, p)| w * p).sum();
            let v = e.max(1e-10).log10();
            max = max.max(v);
            *slot = v as f32;
        }
    }
    let floor = (max - 8.0) as f32;
    for v in out.iter_mut().flatten() {
        *v = (v.max(floor) + 4.0) / 4.0;
    }
    out
}
