//! Linear convolution via direct sum for small inputs and zero-padded `f64` FFT otherwise.

use rustfft::FftPlanner;
use rustfft::num_complex::Complex64;

/// Inputs whose direct cost `n * m` is at most this use the direct path.
const DIRECT_LIMIT: usize = 64;

/// Full linear convolution of `input` with `ir`.
///
/// The output length is `input.len() + ir.len() - 1`. An empty `input` or an
/// empty `ir` returns an empty `Vec`. Large inputs use an FFT zero-padded to
/// the next power of two; tiny inputs use a direct O(n*m) sum.
pub fn convolve(input: &[f32], ir: &[f32]) -> Vec<f32> {
    if input.is_empty() || ir.is_empty() {
        return Vec::new();
    }
    let out_len = input.len() + ir.len() - 1;
    if input.len() * ir.len() <= DIRECT_LIMIT {
        return convolve_direct(input, ir, out_len);
    }

    let size = out_len.next_power_of_two();
    let mut planner = FftPlanner::<f64>::new();
    let forward = planner.plan_fft_forward(size);
    let inverse = planner.plan_fft_inverse(size);

    let mut a = to_padded(input, size);
    let mut b = to_padded(ir, size);
    forward.process(&mut a);
    forward.process(&mut b);
    for (x, y) in a.iter_mut().zip(b.iter()) {
        *x *= *y;
    }
    inverse.process(&mut a);

    let scale = 1.0 / size as f64;
    a.iter().take(out_len).map(|c| (c.re * scale) as f32).collect()
}

/// Direct O(n*m) convolution accumulated in `f64`.
fn convolve_direct(input: &[f32], ir: &[f32], out_len: usize) -> Vec<f32> {
    let mut out = vec![0.0f64; out_len];
    for (i, &x) in input.iter().enumerate() {
        for (j, &h) in ir.iter().enumerate() {
            if let Some(slot) = out.get_mut(i + j) {
                *slot += f64::from(x) * f64::from(h);
            }
        }
    }
    out.iter().map(|&v| v as f32).collect()
}

/// Converts samples to complex `f64` and zero-pads to `size`.
fn to_padded(samples: &[f32], size: usize) -> Vec<Complex64> {
    let mut buffer: Vec<Complex64> = samples.iter().map(|&s| Complex64::new(f64::from(s), 0.0)).collect();
    buffer.resize(size, Complex64::new(0.0, 0.0));
    buffer
}
