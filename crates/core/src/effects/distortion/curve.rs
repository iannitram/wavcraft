use super::params::{COUNT, LINEAR, MAX_POINTS, POINTS, RANGE};

/// Steps in a transfer table over 0 to full scale.
pub(super) const STEPS: usize = 4096;
/// Pieces the smoothed curve is drawn with.
const PIECES: usize = 1024;
/// Curve Smoothing (0 to 1) at or under this is straight lines.
const STRAIGHT: f64 = 0.004;
/// A first step narrower than this (dB) counts as vertical: the curve is flat below it.
const VERTICAL: f64 = 0.5;
pub const MIN_POINTS: usize = 2;

fn gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// The points of curve `side` (0 Positive, 1 Negative) from the parameter list, left to right.
pub fn points(p: &[f64], side: usize) -> Vec<(f64, f64)> {
    let side = side.min(1);
    let n = p.get(COUNT[side]).map_or(MIN_POINTS, |n| n.round() as usize).clamp(MIN_POINTS, MAX_POINTS);
    let at = |i: usize| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(0.0).clamp(-120.0, 0.0);
    let mut out: Vec<(f64, f64)> = (0..n).map(|k| (at(POINTS[side] + 2 * k), at(POINTS[side] + 2 * k + 1))).collect();
    // A stable sort: points above each other keep their order, which is a vertical step.
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// The curve drawn through `points` with Curve Smoothing `smoothing` (0 to 1), as a line of
/// (input, output) from left to right.
pub fn shape(points: &[(f64, f64)], smoothing: f64) -> Vec<(f64, f64)> {
    if points.len() < 3 || smoothing <= STRAIGHT || !smoothing.is_finite() {
        return points.to_vec();
    }
    let degree = points.len() - 1;
    // ln of the binomial coefficients.
    let mut binomial = vec![0.0f64; degree + 1];
    for k in 1..=degree {
        binomial[k] = binomial[k - 1] + (((degree - k + 1) as f64) / k as f64).ln();
    }
    let mut out = Vec::with_capacity(PIECES + 1);
    out.push(points[0]);
    let mut weights = vec![0.0f64; degree + 1];
    for i in 1..PIECES {
        let t = i as f64 / PIECES as f64;
        let (lt, lu) = (t.ln(), (1.0 - t).ln());
        let mut top = f64::NEG_INFINITY;
        for (k, w) in weights.iter_mut().enumerate() {
            *w = (binomial[k] + k as f64 * lt + (degree - k) as f64 * lu) / smoothing;
            top = top.max(*w);
        }
        let (mut sum, mut x, mut y) = (0.0, 0.0, 0.0);
        for (w, pt) in weights.iter().zip(points) {
            let w = (w - top).exp();
            sum += w;
            x += w * pt.0;
            y += w * pt.1;
        }
        out.push((x / sum, y / sum));
    }
    out.push(points[degree]);
    out
}

/// The line's height at `x`, held flat past its ends. `from` is where the last search stopped:
/// callers go left to right.
fn height(line: &[(f64, f64)], x: f64, from: &mut usize) -> f64 {
    while *from + 1 < line.len() && line[*from + 1].0 < x {
        *from += 1;
    }
    let a = line[*from];
    let Some(&b) = line.get(*from + 1) else { return a.1 };
    if x <= a.0 {
        return a.1;
    }
    let span = b.0 - a.0;
    if span <= 0.0 { b.1 } else { a.1 + (b.1 - a.1) * (x - a.0) / span }
}

/// The transfer table of curve `side`: output amplitude at each of 4096 steps of input
/// amplitude, and at silence.
pub fn table(p: &[f64], side: usize, smoothing: f64) -> Vec<f64> {
    let pts = points(p, side);
    let line = shape(&pts, smoothing);
    let mut out = Vec::with_capacity(STEPS + 1);
    out.push(0.0);
    let mut from = 0;
    if p.get(LINEAR).is_some_and(|v| *v >= 0.5) {
        let range = p.get(RANGE).map_or(60.0, |r| r.abs()).max(1.0);
        let line: Vec<(f64, f64)> = line.iter().map(|(x, y)| (1.0 + x / range, (1.0 + y / range).max(0.0))).collect();
        out.extend((1..=STEPS).map(|k| height(&line, k as f64 / STEPS as f64, &mut from)));
        return out;
    }
    let (first, second) = (pts[0], pts[1]);
    let (x0, y0) = (gain(first.0), gain(first.1));
    let step = second.0 - first.0;
    let slope = if step < VERTICAL { 0.0 } else { (second.1 - first.1) / step * y0 / x0 };
    for k in 1..=STEPS {
        let x = k as f64 / STEPS as f64;
        out.push(if x < x0 { y0 + (x - x0) * slope } else { gain(height(&line, 20.0 * x.log10(), &mut from)) });
    }
    out
}
