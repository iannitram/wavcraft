//! Unit tests for the four-band Multiband Compressor.

use std::f64::consts::PI;

use super::super::common::to_db;
use super::dsp::MultibandCore;
use super::params::{MULTIBAND_PARAMS, multiband};

#[test]
fn multiband_at_unity_sums_back_to_the_input_spectrum() {
    let mut p: Vec<f64> = MULTIBAND_PARAMS.iter().map(|d| d.default).collect();
    for b in 0..4 {
        p[multiband::BAND + b * multiband::STRIDE + 2] = 1.0;
    }
    let mut core = MultibandCore::new(&p, 1, 48_000);
    let x: Vec<f32> = (0..48_000).map(|n| (0.5 * (2.0 * PI * 1000.0 * n as f64 / 48_000.0).sin()) as f32).collect();
    let mut y = vec![0.0f32; x.len()];
    core.run(&[&x], &mut [&mut y]);
    let rms = |v: &[f32]| (v.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
    let (a, b) = (rms(&x[24_000..]), rms(&y[24_000..]));
    assert!((to_db(b) - to_db(a)).abs() < 0.1, "{a} {b}");
}
