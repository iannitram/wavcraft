//! Autoregressive predictor estimation and dense linear system solver for DeClicker repair.

use crate::diagnostics::declick::params::ORDER;

/// Levinson-Durbin: predictor coefficients `c` (x[t] ~ sum c[j-1] x[t-j]) from autocorrelation.
pub(in crate::diagnostics::declick) fn levinson(r: &[f64; ORDER + 1]) -> Option<[f64; ORDER]> {
    let mut c = [0.0f64; ORDER];
    let mut err = r[0];
    for i in 0..ORDER {
        let acc: f64 = r[i + 1] - (0..i).map(|j| c[j] * r[i - j]).sum::<f64>();
        let k = acc / err;
        if !k.is_finite() || k.abs() >= 1.0 {
            return None;
        }
        let prev = c;
        c[i] = k;
        for j in 0..i {
            c[j] = prev[j] - k * prev[i - 1 - j];
        }
        err *= 1.0 - k * k;
        if err <= 0.0 {
            return None;
        }
    }
    Some(c)
}

/// Gaussian elimination with partial pivoting on an `n` x `n` system.
pub(in crate::diagnostics::declick) fn solve(mut m: Vec<f64>, mut b: Vec<f64>, n: usize) -> Option<Vec<f64>> {
    for col in 0..n {
        let piv = (col..n).max_by(|&i, &j| m[i * n + col].abs().total_cmp(&m[j * n + col].abs()))?;
        if m[piv * n + col].abs() < 1e-14 {
            return None;
        }
        if piv != col {
            for k in 0..n {
                m.swap(piv * n + k, col * n + k);
            }
            b.swap(piv, col);
        }
        for row in col + 1..n {
            let f = m[row * n + col] / m[col * n + col];
            if f != 0.0 {
                for k in col..n {
                    m[row * n + k] -= f * m[col * n + k];
                }
                b[row] -= f * b[col];
            }
        }
    }
    let mut x = vec![0.0f64; n];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|j| m[i * n + j] * x[j]).sum();
        x[i] = (b[i] - s) / m[i * n + i];
    }
    Some(x)
}
