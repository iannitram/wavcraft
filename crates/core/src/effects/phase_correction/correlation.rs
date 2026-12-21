//! Cross-correlation lag measurement for Automatic Phase Correction (B076).

use std::io;
use std::ops::Range;

use rustfft::FftPlanner;
use rustfft::num_complex::Complex32;

use crate::doc::DocState;

/// Frames per correlation block (the FFT size is the next power of two above block + max lag).
const BLOCK: usize = 16_384;

/// The lag of `ch[1]` against `ch[0]` over `range`, within +-`max_lag` frames, and whether the
/// correlation at that lag is negative. A positive lag means the right channel is late. Silence
/// gives `(0, false)`.
pub fn measure_lag(doc: &DocState, range: Range<u64>, ch: [usize; 2], max_lag: usize) -> io::Result<(i32, bool)> {
    let len = range.end.saturating_sub(range.start) as usize;
    let max_lag = max_lag.min(len / 2);
    let block = BLOCK.min(len.max(1));
    let size = (block + max_lag).next_power_of_two().max(2);
    let mut planner = FftPlanner::<f32>::new();
    let fwd = planner.plan_fft_forward(size);
    let inv = planner.plan_fft_inverse(size);
    let mut sum = vec![0.0f64; 2 * max_lag + 1];
    let (mut a, mut b) = (vec![0.0f32; block + max_lag], vec![0.0f32; block + max_lag]);
    let mut fa = vec![Complex32::new(0.0, 0.0); size];
    let mut fb = vec![Complex32::new(0.0, 0.0); size];
    let mut at = range.start;
    while at < range.end {
        let n = block.min((range.end - at) as usize);
        // Left: this block. Right: the block plus max_lag frames of lookahead (so a late right
        // channel is found), zeros past the range.
        let extra = max_lag.min((range.end - at) as usize - n);
        a[..n].fill(0.0);
        let got = doc.read(ch[0], at, &mut a[..n])?;
        a[got..n].fill(0.0);
        let got = doc.read(ch[1], at, &mut b[..n + extra])?;
        b[got..n + extra].fill(0.0);
        for k in 0..size {
            fa[k] = Complex32::new(if k < n { a[k] } else { 0.0 }, 0.0);
            fb[k] = Complex32::new(if k < n + extra { b[k] } else { 0.0 }, 0.0);
        }
        fwd.process(&mut fa);
        fwd.process(&mut fb);
        for k in 0..size {
            fa[k] = fa[k].conj() * fb[k];
        }
        inv.process(&mut fa);
        // c[k] = sum_t left[t] * right[t + k]; negative lags wrap to the top of the array.
        for (i, s) in sum.iter_mut().enumerate() {
            let lag = i as i64 - max_lag as i64;
            let idx = lag.rem_euclid(size as i64) as usize;
            *s += f64::from(fa[idx].re) / size as f64;
        }
        at += n as u64;
    }
    let (best, peak) = sum.iter().enumerate().fold((max_lag, 0.0f64), |m, (i, v)| if v.abs() > m.1.abs() { (i, *v) } else { m });
    if peak.abs() < 1e-12 {
        return Ok((0, false));
    }
    Ok((best as i32 - max_lag as i32, peak < 0.0))
}
