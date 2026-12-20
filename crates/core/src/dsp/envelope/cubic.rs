//! Cubic Hermite envelope evaluators (Catmull-Rom spline and monotone PCHIP).

/// Monotone PCHIP evaluation. Expects validated points.
pub(super) fn monotone_eval(points: &[(f32, f32)], times: &[f32]) -> Vec<f32> {
    let n = points.len();
    let ts = |k: usize| f64::from(points[k].0);
    let gs = |k: usize| f64::from(points[k].1);

    // Compute segment widths and slopes
    let mut h = vec![0.0_f64; n - 1];
    let mut d = vec![0.0_f64; n - 1];
    for k in 0..n - 1 {
        h[k] = ts(k + 1) - ts(k);
        d[k] = (gs(k + 1) - gs(k)) / h[k];
    }

    // Compute tangents
    let mut tangents = vec![0.0_f64; n];
    tangents[0] = d[0];
    tangents[n - 1] = d[n - 2];

    for k in 1..n - 1 {
        if d[k - 1] * d[k] <= 0.0 {
            // Flat or extremum knot
            tangents[k] = 0.0;
        } else {
            // Weighted harmonic mean of slopes
            let w1 = 2.0 * h[k] + h[k - 1];
            let w2 = h[k] + 2.0 * h[k - 1];
            tangents[k] = (w1 + w2) / (w1 / d[k - 1] + w2 / d[k]);
        }
    }

    let first = points[0];
    let last = points[n - 1];
    let mut result = Vec::with_capacity(times.len());
    for &t in times {
        if t <= first.0 {
            result.push(first.1);
        } else if t >= last.0 {
            result.push(last.1);
        } else {
            // Find the segment
            let k = points.partition_point(|p| p.0 <= t).saturating_sub(1).min(n - 2);

            let s = (f64::from(t) - ts(k)) / h[k];
            let s2 = s * s;
            let s3 = s2 * s;

            // Hermite basis functions
            let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
            let h10 = s3 - 2.0 * s2 + s;
            let h01 = -2.0 * s3 + 3.0 * s2;
            let h11 = s3 - s2;

            // Evaluate
            let value = h00 * gs(k) + h10 * h[k] * tangents[k] + h01 * gs(k + 1) + h11 * h[k] * tangents[k + 1];
            result.push(value as f32);
        }
    }
    result
}

/// Cubic Hermite evaluation with Catmull-Rom tangents. Expects validated points.
pub(super) fn spline_eval(points: &[(f32, f32)], times: &[f32]) -> Vec<f32> {
    let n = points.len();
    let ts = |k: usize| f64::from(points[k].0);
    let gs = |k: usize| f64::from(points[k].1);

    let mut tangents = vec![0.0_f64; n];
    tangents[0] = (gs(1) - gs(0)) / (ts(1) - ts(0));
    tangents[n - 1] = (gs(n - 1) - gs(n - 2)) / (ts(n - 1) - ts(n - 2));
    for (k, m) in tangents.iter_mut().enumerate().take(n - 1).skip(1) {
        *m = (gs(k + 1) - gs(k - 1)) / (ts(k + 1) - ts(k - 1));
    }

    let first = points[0];
    let last = points[n - 1];
    let mut result = Vec::with_capacity(times.len());
    for &t in times {
        if t <= first.0 {
            result.push(first.1);
        } else if t >= last.0 {
            result.push(last.1);
        } else {
            let k = points.partition_point(|p| p.0 <= t).saturating_sub(1).min(n - 2);
            let h = ts(k + 1) - ts(k);
            let s = (f64::from(t) - ts(k)) / h;
            let s2 = s * s;
            let s3 = s2 * s;
            let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
            let h10 = s3 - 2.0 * s2 + s;
            let h01 = -2.0 * s3 + 3.0 * s2;
            let h11 = s3 - s2;
            let value = h00 * gs(k) + h10 * h * tangents[k] + h01 * gs(k + 1) + h11 * h * tangents[k + 1];
            result.push(value as f32);
        }
    }
    result
}
