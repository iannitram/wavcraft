//! Slaney mel scale conversions and triangular filterbank for Whisper.

use super::{N_FFT, N_MELS, SAMPLE_RATE};

/// Slaney's mel scale (the one Whisper's filterbank uses): linear, 3 mels per 200 Hz, below
/// 1 kHz, logarithmic above, 27 mels per factor of 6.4.
pub(super) fn hz_to_mel(hz: f64) -> f64 {
    const F_SP: f64 = 200.0 / 3.0;
    let min_log_mel = 1_000.0 / F_SP;
    if hz >= 1_000.0 { min_log_mel + (hz / 1_000.0).ln() / (6.4f64.ln() / 27.0) } else { hz / F_SP }
}

/// The inverse of [`hz_to_mel`].
pub(super) fn mel_to_hz(mel: f64) -> f64 {
    const F_SP: f64 = 200.0 / 3.0;
    let min_log_mel = 1_000.0 / F_SP;
    if mel >= min_log_mel { 1_000.0 * ((6.4f64.ln() / 27.0) * (mel - min_log_mel)).exp() } else { F_SP * mel }
}

/// The 80 triangular filters over the 201 FFT bins: centres evenly spaced in mels from 0 Hz to
/// 8 kHz, each scaled by 2 / its width in Hz (Slaney's area normalisation).
pub(super) fn filterbank() -> Vec<Vec<f64>> {
    let bins = N_FFT / 2 + 1;
    let top = hz_to_mel(f64::from(SAMPLE_RATE) / 2.0);
    let edges: Vec<f64> = (0..N_MELS + 2).map(|i| mel_to_hz(top * i as f64 / (N_MELS + 1) as f64)).collect();
    let mut bank = Vec::with_capacity(N_MELS);
    for m in 0..N_MELS {
        let (lo, mid, hi) = (edges[m], edges[m + 1], edges[m + 2]);
        let norm = 2.0 / (hi - lo);
        let row = (0..bins)
            .map(|k| {
                let f = k as f64 * f64::from(SAMPLE_RATE) / N_FFT as f64;
                let rising = (f - lo) / (mid - lo);
                let falling = (hi - f) / (hi - mid);
                rising.min(falling).max(0.0) * norm
            })
            .collect();
        bank.push(row);
    }
    bank
}
