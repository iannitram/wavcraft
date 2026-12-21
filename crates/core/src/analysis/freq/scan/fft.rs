//! Windowed FFT power accumulator and dB spectrum builder.

use rustfft::FftPlanner;
use rustfft::num_complex::Complex32;

use crate::doc::DocState;

use super::super::spectrum::Spectrum;
use super::super::types::{FLOOR_DB, FftWindow};

/// Windows and transforms, accumulating power per bin.
pub(super) struct Analyser {
    fft: std::sync::Arc<dyn rustfft::Fft<f32>>,
    window: Vec<f32>,
    /// Divides a bin's magnitude into a sine's amplitude: half the window's sum.
    norm: f32,
    scratch: Vec<Complex32>,
}

impl Analyser {
    /// Plan a forward FFT of size `n`, precompute window coefficients, and calculate the coherent gain normalizer.
    pub(super) fn new(n: usize, w: FftWindow) -> Analyser {
        let window = w.coefficients(n);
        // A real sine splits its amplitude evenly between positive and negative frequencies, so coherent gain is sum(w) / 2.
        let norm = window.iter().sum::<f32>() * 0.5;
        Analyser { fft: FftPlanner::new().plan_fft_forward(n), window, norm, scratch: vec![Complex32::new(0.0, 0.0); n] }
    }

    /// Add the power spectrum of `samples` (exactly the FFT size) into `power`.
    pub(super) fn add(&mut self, samples: &[f32], power: &mut [f64]) {
        for ((s, w), c) in samples.iter().zip(&self.window).zip(self.scratch.iter_mut()) {
            *c = Complex32::new(s * w, 0.0);
        }
        self.fft.process(&mut self.scratch);
        let k = 1.0 / (self.norm as f64 * self.norm as f64);
        for (p, c) in power.iter_mut().zip(&self.scratch) {
            *p += (c.re as f64 * c.re as f64 + c.im as f64 * c.im as f64) * k;
        }
    }
}

/// Convert linear power to decibels (`10 * log10(power)`), clamped at `FLOOR_DB`.
fn to_db(power: f64) -> f32 {
    ((10.0 * power.max(1e-30).log10()) as f32).max(FLOOR_DB)
}

/// Average accumulated per-channel and mean power spectra over `count` windows and convert bins to dB.
pub(super) fn finish(doc: &DocState, ids: Vec<usize>, n: usize, power: &[Vec<f64>], count: usize) -> Spectrum {
    let bins = n / 2 + 1;
    let c = count.max(1) as f64;
    let channels: Vec<Vec<f32>> = power.iter().map(|p| p.iter().map(|&v| to_db(v / c)).collect()).collect();
    let k = power.len().max(1) as f64;
    let mean = (0..bins).map(|b| to_db(power.iter().map(|p| p[b]).sum::<f64>() / k / c)).collect();
    Spectrum { sample_rate: doc.sample_rate(), fft_size: n, channel_ids: ids, channels, mean }
}
