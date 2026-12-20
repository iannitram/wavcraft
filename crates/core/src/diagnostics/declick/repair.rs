use std::io;
use std::ops::Range;
use std::sync::atomic::AtomicBool;

use super::detect::scan;
use super::params::{AUTO_LABEL, AutoParams, CONTEXT, LABEL, MAX_REPAIR_WIDTH, ORDER, PEAK_LIMIT, Params, invalid};
use crate::diagnostics::Region;
use crate::diagnostics::declip::Repair;
use crate::doc::DocState;
use crate::doc::edit::{ChannelMask, Crossfades, EditError};

/// New samples for one click, or `None` when it cannot be redrawn.
pub(crate) fn fit(doc: &DocState, r: &Region) -> io::Result<Option<Vec<f32>>> {
    if r.len > MAX_REPAIR_WIDTH {
        return Ok(None);
    }
    let total = doc.len_frames();
    let left = r.start.min(CONTEXT as u64) as usize;
    let right = (total - r.end()).min(CONTEXT as u64) as usize;
    if left < 1 || right < 1 {
        return Ok(None);
    }
    let n = r.len as usize;
    let mut seg = vec![0.0f32; left + n + right];
    let want = seg.len();
    if doc.read(r.channel, r.start - left as u64, &mut seg)? != want {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length"));
    }
    let known = |i: usize| i < left || i >= left + n;
    let line = |seg: &mut [f32]| {
        let (a, b) = (f64::from(seg[left - 1]), f64::from(seg[left + n]));
        for i in 0..n {
            seg[left + i] = (a + (b - a) * (i as f64 + 1.0) / (n as f64 + 1.0)) as f32;
        }
    };
    if left < ORDER || right < ORDER {
        line(&mut seg);
        return Ok(Some(seg[left..left + n].to_vec()));
    }
    // Autocorrelation of the two sides, which together hold only good samples.
    let mut r_ac = [0.0f64; ORDER + 1];
    for side in [&seg[..left], &seg[left + n..]] {
        for (lag, slot) in r_ac.iter_mut().enumerate() {
            *slot += side.iter().zip(&side[lag..]).map(|(a, b)| f64::from(*a) * f64::from(*b)).sum::<f64>();
        }
    }
    if r_ac[0] < 1e-12 {
        return Ok(None);
    }
    r_ac[0] *= 1.0 + 1e-9;
    let Some(coef) = levinson(&r_ac) else {
        line(&mut seg);
        return Ok(Some(seg[left..left + n].to_vec()));
    };
    // Prediction-error kernel a = [1, -c1, .., -cp]; minimise sum_t (sum_j a_j s[t-j])^2 over the
    // unknowns s[left..left+n].
    let mut a = [0.0f64; ORDER + 1];
    a[0] = 1.0;
    for j in 1..=ORDER {
        a[j] = -coef[j - 1];
    }
    let mut bm = vec![0.0f64; n * n];
    let mut rhs = vec![0.0f64; n];
    for t in left..left + n + ORDER {
        if t >= seg.len() {
            break;
        }
        let konst: f64 = (0..=ORDER).filter(|&j| t >= j && known(t - j)).map(|j| a[j] * f64::from(seg[t - j])).sum();
        let unk: Vec<(usize, f64)> = (0..=ORDER).filter(|&j| t >= j && !known(t - j)).map(|j| (t - j - left, a[j])).collect();
        for &(i, ai) in &unk {
            rhs[i] -= ai * konst;
            for &(j, aj) in &unk {
                bm[i * n + j] += ai * aj;
            }
        }
    }
    let trace: f64 = (0..n).map(|i| bm[i * n + i]).sum::<f64>() / n as f64;
    for i in 0..n {
        bm[i * n + i] += 1e-9 * trace.max(1e-12);
    }
    match solve(bm, rhs, n) {
        Some(u) if u.iter().all(|v| v.is_finite()) => Ok(Some(u.iter().map(|v| v.clamp(-PEAK_LIMIT, PEAK_LIMIT) as f32).collect())),
        _ => {
            line(&mut seg);
            Ok(Some(seg[left..left + n].to_vec()))
        }
    }
}

/// Levinson-Durbin: predictor coefficients `c` (x[t] ~ sum c[j-1] x[t-j]) from autocorrelation.
pub(super) fn levinson(r: &[f64; ORDER + 1]) -> Option<[f64; ORDER]> {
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
pub(super) fn solve(mut m: Vec<f64>, mut b: Vec<f64>, n: usize) -> Option<Vec<f64>> {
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

fn repair(
    doc: &DocState,
    range: Range<u64>,
    channels: ChannelMask,
    params: &Params,
    label: &'static str,
    xf: Crossfades,
    cancel: &AtomicBool,
) -> Result<Repair, EditError> {
    let found = scan(doc, range, channels, params, cancel)?;
    let r = crate::diagnostics::repair_regions(doc, &found.regions, label, xf, cancel, fit)?;
    Ok(Repair { edit: r.edit, found: found.regions.len(), repaired: r.repaired, skipped: r.skipped, truncated: found.truncated })
}

/// DeClicker: scan `range` of `channels` (empty range: the whole file) and redraw every click,
/// as one edit labelled "DeClicker".
pub fn declick(
    doc: &DocState,
    range: Range<u64>,
    channels: ChannelMask,
    params: &Params,
    xf: Crossfades,
    cancel: &AtomicBool,
) -> Result<Repair, EditError> {
    repair(doc, range, channels, params, LABEL, xf, cancel)
}

/// Automatic Click Remover: detect and repair in one command, as one edit labelled
/// "Automatic Click Remover". Gives the same samples as [`declick`] at the mapped settings.
pub fn auto_click_remove(
    doc: &DocState,
    range: Range<u64>,
    channels: ChannelMask,
    params: &AutoParams,
    xf: Crossfades,
    cancel: &AtomicBool,
) -> Result<Repair, EditError> {
    params.validate().map_err(invalid)?;
    repair(doc, range, channels, &params.to_params(), AUTO_LABEL, xf, cancel)
}
