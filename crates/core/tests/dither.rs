//! Dither and noise shaping (roadmap A163): measured on spectra and correlations.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::f64::consts::PI;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use wavcraft_core::convert::{self, ConvertSettings};
use wavcraft_core::dither::{DitherSettings, DitherType, Ditherer, Shaping};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::save::{AiffKind, SampleType, SaveFormat, quantize, save_dithered, save_wav};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "dither/convert_and_save.rs"]
mod convert_and_save;
#[path = "dither/dsp_and_shaping.rs"]
mod dsp_and_shaping;

const RATE: f64 = 48_000.0;

/// Build [`DitherSettings`] with the given type and shaping.
fn settings(dither: DitherType, shaping: Shaping) -> DitherSettings {
    DitherSettings { dither, shaping, ..DitherSettings::default() }
}

/// A sine of `amp` (full scale 1) at a bin-centred frequency near 1 kHz, `n` samples (n = 65536).
fn tone(n: usize, amp: f64) -> (Vec<f32>, usize) {
    let bin = 1365; // of 65536: 999.7 Hz at 48 kHz
    let w = 2.0 * PI * bin as f64 / n as f64;
    ((0..n).map(|i| (amp * (w * i as f64).sin()) as f32).collect(), bin)
}

/// Quantize `x` through a single-channel [`Ditherer`].
fn run(s: &DitherSettings, x: &[f32], bits: u32) -> Vec<i32> {
    let mut out = vec![0; x.len()];
    Ditherer::new(s, 0).process(x, bits, &mut out);
    out
}

/// Power spectrum of `x` (Hann window), bins 0..=n/2.
fn power(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    let mut buf: Vec<Complex<f64>> =
        x.iter().enumerate().map(|(i, v)| Complex::new(v * (0.5 - 0.5 * (2.0 * PI * i as f64 / n as f64).cos()), 0.0)).collect();
    FftPlanner::new().plan_fft_forward(n).process(&mut buf);
    buf[..=n / 2].iter().map(|c| c.norm_sqr()).collect()
}

/// Average power spectrum over 4096-sample segments of `x`.
fn welch(x: &[f64]) -> Vec<f64> {
    let seg = 4096;
    let mut acc = vec![0.0; seg / 2 + 1];
    let mut count = 0.0;
    for c in x.chunks_exact(seg) {
        for (a, p) in acc.iter_mut().zip(power(c)) {
            *a += p;
        }
        count += 1.0;
    }
    acc.iter().map(|a| a / count).collect()
}

/// Sum of `spec` between two frequencies (Hz) for a transform of `2 * (spec.len() - 1)` points.
fn band(spec: &[f64], lo: f64, hi: f64) -> f64 {
    let n = 2.0 * (spec.len() - 1) as f64;
    let (a, b) = ((lo / RATE * n) as usize, (hi / RATE * n) as usize);
    spec[a..b].iter().sum()
}

/// Convert a power ratio to decibels.
fn db(ratio: f64) -> f64 {
    10.0 * ratio.log10()
}

/// Quantization error in LSB units.
fn error_lsb(x: &[f32], q: &[i32], bits: u32) -> Vec<f64> {
    let scale = (1u64 << (bits - 1)) as f64;
    x.iter().zip(q).map(|(&x, &q)| f64::from(q) - f64::from(x) * scale).collect()
}

/// Widen `f32` samples to `f64`.
fn as_f64(x: &[f32]) -> Vec<f64> {
    x.iter().map(|&v| f64::from(v)).collect()
}

/// Pearson correlation coefficient between `a` and `b`.
fn correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        sab += (x - ma) * (y - mb);
        saa += (x - ma).powi(2);
        sbb += (y - mb).powi(2);
    }
    sab / (saa * sbb).sqrt()
}
