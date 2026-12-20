//! Kaiser-windowed sinc interpolation kernel table and lookup.

use std::f64::consts::PI;

use super::Quality;

/// Modified Bessel function of the first kind, order 0 (the Kaiser window's shape).
fn bessel_i0(x: f64) -> f64 {
    let q = x * x / 4.0;
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..60 {
        term *= q / (k * k) as f64;
        sum += term;
        if term < 1e-14 * sum {
            break;
        }
    }
    sum
}

/// Tabulated half-kernel of a Kaiser-windowed sinc filter.
#[derive(Debug, Clone)]
pub(super) struct Kernel {
    /// Kernel half-width in input frames.
    width: f64,
    /// Kernel samples per input frame.
    steps: f64,
    /// The kernel from 0 to `width`, one extra zero at the end for interpolation.
    table: Vec<f32>,
}

impl Kernel {
    pub(super) fn new(ratio: f64, quality: Quality) -> Kernel {
        let (half, beta, cutoff, os) = quality.design();
        // Going down in rate the kernel is stretched so everything above the new Nyquist is cut.
        let scale = (1.0 / ratio).min(1.0);
        let gain = cutoff * scale;
        let width = half / scale;
        let n = (width * os as f64).ceil() as usize;
        let i0_beta = bessel_i0(beta);
        let mut table = Vec::with_capacity(n + 2);
        for i in 0..=n {
            let t = i as f64 / os as f64;
            let x = PI * gain * t;
            let sinc = if x.abs() < 1e-12 { 1.0 } else { x.sin() / x };
            let r = (t / width).min(1.0);
            let window = bessel_i0(beta * (1.0 - r * r).sqrt()) / i0_beta;
            table.push((gain * sinc * window) as f32);
        }
        table.push(0.0);
        Kernel { width, steps: os as f64, table }
    }

    pub(super) fn width(&self) -> f64 {
        self.width
    }

    pub(super) fn eval(&self, t: f64) -> f32 {
        let u = t.abs() * self.steps;
        let i = u as usize;
        match (self.table.get(i), self.table.get(i + 1)) {
            (Some(a), Some(b)) => a + (b - a) * (u - i as f64) as f32,
            _ => 0.0,
        }
    }
}
