//! Lasso gesture vertex parser.

/// Parse `GESTURE lasso` vertex arguments into at least 3 `(frame, hz)` points clamped to `total`.
/// Accepts either `frame,hz` tokens or alternating `frame hz` token pairs.
pub(in crate::app) fn parse_lasso_points(tokens: &[&str], total: usize) -> Option<Vec<(usize, f32)>> {
    if tokens.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    if tokens.iter().all(|t| t.contains(',')) {
        for t in tokens {
            let (f, h) = t.split_once(',')?;
            let frame = f.parse::<usize>().ok()?.min(total);
            let hz = h.parse::<f32>().ok()?;
            if !hz.is_finite() {
                return None;
            }
            out.push((frame, hz));
        }
    } else {
        let (pairs, rem) = tokens.as_chunks::<2>();
        if !rem.is_empty() {
            return None;
        }
        for &[f, h] in pairs {
            let frame = f.parse::<usize>().ok()?.min(total);
            let hz = h.parse::<f32>().ok()?;
            if !hz.is_finite() {
                return None;
            }
            out.push((frame, hz));
        }
    }
    (out.len() >= 3).then_some(out)
}
