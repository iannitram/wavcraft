use std::io;
use std::ops::Range;
use std::sync::atomic::AtomicBool;

use super::params::{FIT_SIDE, LABEL, MAX_REPAIR_RUN, PEAK_LIMIT, Params, Repair};
use super::scan::scan;
use crate::diagnostics::{Region, repair_regions};
use crate::doc::DocState;
use crate::doc::edit::{ChannelMask, Crossfades, EditError};

/// New samples for one run, or `None` when it cannot be redrawn.
pub(crate) fn fit(doc: &DocState, r: &Region) -> io::Result<Option<Vec<f32>>> {
    if r.len > MAX_REPAIR_RUN {
        return Ok(None);
    }
    let total = doc.len_frames();
    let before = r.start.min(FIT_SIDE as u64) as usize;
    let after = (total - r.end()).min(FIT_SIDE as u64) as usize;
    if before < 2 || after < 2 {
        return Ok(None);
    }
    let n = r.len as usize;
    let mut left = vec![0.0f32; before];
    let mut right = vec![0.0f32; after];
    let mut run = vec![0.0f32; n];
    if doc.read(r.channel, r.start - before as u64, &mut left)? != before
        || doc.read(r.channel, r.end(), &mut right)? != after
        || doc.read(r.channel, r.start, &mut run)? != n
    {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length"));
    }
    // Positions are offsets from the run's first frame, scaled to about -1..1 for a stable fit.
    let centre = (n as f64 - 1.0) / 2.0;
    let scale = n as f64 / 2.0 + FIT_SIDE as f64;
    let points = left
        .iter()
        .enumerate()
        .map(|(j, &y)| ((j as f64 - before as f64), f64::from(y)))
        .chain(right.iter().enumerate().map(|(j, &y)| ((n + j) as f64, f64::from(y))));
    // Normal equations of a cubic least squares fit.
    let mut a = [[0.0f64; 5]; 4];
    for (p, y) in points {
        let x = (p - centre) / scale;
        let pw = [1.0, x, x * x, x * x * x];
        for i in 0..4 {
            for j in 0..4 {
                a[i][j] += pw[i] * pw[j];
            }
            a[i][4] += pw[i] * y;
        }
    }
    let Some(c) = solve4(a) else { return Ok(None) };
    let out = run
        .iter()
        .enumerate()
        .map(|(i, &orig)| {
            let x = (i as f64 - centre) / scale;
            let v = c[0] + x * (c[1] + x * (c[2] + x * c[3]));
            // Keep the sign of the clipped run, never lower than the clipped sample, never wild.
            let sign = if orig < 0.0 { -1.0 } else { 1.0 };
            let mag = (sign * v).max(f64::from(orig.abs())).min(PEAK_LIMIT);
            (sign * mag) as f32
        })
        .collect();
    Ok(Some(out))
}

/// Gaussian elimination with partial pivoting on a 4x4 system (augmented column 4).
fn solve4(mut a: [[f64; 5]; 4]) -> Option<[f64; 4]> {
    for col in 0..4 {
        let piv = (col..4).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[piv][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, piv);
        for row in col + 1..4 {
            let f = a[row][col] / a[col][col];
            let pivot_row = a[col];
            for (dst, src) in a[row].iter_mut().zip(pivot_row).skip(col) {
                *dst -= f * src;
            }
        }
    }
    let mut x = [0.0f64; 4];
    for i in (0..4).rev() {
        let s: f64 = (i + 1..4).map(|j| a[i][j] * x[j]).sum();
        x[i] = (a[i][4] - s) / a[i][i];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// Scan `range` of `channels` (empty range: the whole file) and redraw every clipped run, as
/// one edit labelled "DeClipper". Only the channels that had a run are rewritten.
pub fn declip(
    doc: &DocState,
    range: Range<u64>,
    channels: ChannelMask,
    params: &Params,
    xf: Crossfades,
    cancel: &AtomicBool,
) -> Result<Repair, EditError> {
    let found = scan(doc, range, channels, params, cancel)?;
    let r = repair_regions(doc, &found.regions, LABEL, xf, cancel, fit)?;
    Ok(Repair { edit: r.edit, found: found.regions.len(), repaired: r.repaired, skipped: r.skipped, truncated: found.truncated })
}
