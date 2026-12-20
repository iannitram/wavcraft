use std::f64::consts::PI;

use super::biquad::{peaking, response_db};

/// Filter gains (dB) whose cascade lands on `targets` at the band centres. Neighbouring peaking
/// filters overlap, so setting each filter to its slider value would pile the skirts up; instead
/// the interaction between bands is solved out: a first guess from the inverse of the one-dB
/// response matrix, then a few corrections from the measured response.
pub(super) fn fit_gains(centres: &[f64], q: f64, targets: &[f64], rate: f64) -> Vec<f64> {
    let n = centres.len();
    if targets.iter().all(|t| *t == 0.0) {
        return vec![0.0; n];
    }
    let w: Vec<f64> = centres.iter().map(|c| 2.0 * PI * c / rate).collect();
    // m[i][j]: response at centre i per dB of filter j.
    let m: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| response_db(&peaking(centres[j], q, 6.0, rate), w[i]) / 6.0).collect()).collect();
    let inv = invert(&m);
    let apply = |inv: &[Vec<f64>], v: &[f64]| -> Vec<f64> { inv.iter().map(|row| row.iter().zip(v).map(|(a, b)| a * b).sum()).collect() };
    let mut g = apply(&inv, targets);
    for _ in 0..3 {
        let got: Vec<f64> =
            (0..n).map(|i| (0..n).map(|j| if g[j] == 0.0 { 0.0 } else { response_db(&peaking(centres[j], q, g[j], rate), w[i]) }).sum()).collect();
        let resid: Vec<f64> = targets.iter().zip(&got).map(|(t, a)| t - a).collect();
        for (x, d) in g.iter_mut().zip(apply(&inv, &resid)) {
            *x = (*x + d).clamp(-90.0, 90.0);
        }
    }
    g
}

/// Inverse by Gauss-Jordan with partial pivoting (the matrix is small and well conditioned).
fn invert(m: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = m.len();
    let mut a: Vec<Vec<f64>> =
        m.iter().enumerate().map(|(i, r)| r.iter().copied().chain((0..n).map(|j| if i == j { 1.0 } else { 0.0 })).collect()).collect();
    for c in 0..n {
        let p = (c..n).max_by(|x, y| a[*x][c].abs().total_cmp(&a[*y][c].abs())).unwrap_or(c);
        a.swap(c, p);
        let d = a[c][c];
        for v in a[c].iter_mut() {
            *v /= d;
        }
        for r in 0..n {
            if r != c {
                let f = a[r][c];
                if f != 0.0 {
                    let pivot = a[c].clone();
                    for (x, y) in a[r].iter_mut().zip(&pivot) {
                        *x -= f * y;
                    }
                }
            }
        }
    }
    a.into_iter().map(|r| r[n..].to_vec()).collect()
}
