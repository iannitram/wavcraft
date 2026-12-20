//! Ruler tick step and sample-snapping helpers for the Multitrack timeline.

use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::ClipId;

use super::super::state::SNAP_PX;

/// A round step in seconds, at least `min` long.
pub(in crate::multitrack_ui) fn ruler_step(min: f32) -> f64 {
    [1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 300.0, 600.0].into_iter().find(|s| *s >= f64::from(min)).unwrap_or(3600.0)
}

/// Collect all snap targets in session samples: 0, playhead, selection edges, markers, and edges
/// of every clip not in `exclude`.
pub(in crate::multitrack_ui) fn collect_snap_targets(mt: &Multitrack, exclude: &[ClipId], playhead: i64) -> Vec<i64> {
    let mut out = Vec::with_capacity(32);
    out.push(0);
    out.push(playhead.max(0));
    let sel = mt.session.edit.selection;
    if sel.end > sel.start {
        out.push(sel.start);
        out.push(sel.end);
    }
    for m in &mt.session.markers {
        out.push(m.start);
        if m.end > m.start {
            out.push(m.end);
        }
    }
    for c in mt.session.all_clips() {
        if !exclude.contains(&c.id) {
            out.push(c.start);
            out.push(c.end());
        }
    }
    out
}

/// Snap `sample` to the nearest target within `SNAP_PX` screen pixels; returns `(result, snapped_to)`.
pub(in crate::multitrack_ui) fn snap_sample(sample: i64, targets: &[i64], px_per_sec: f32, rate_hz: f64) -> (i64, Option<i64>) {
    let tol = ((f64::from(SNAP_PX) / f64::from(px_per_sec.max(1.0))) * rate_hz).round().max(1.0) as i64;
    let best = targets.iter().copied().map(|t| (t, (t - sample).abs())).filter(|&(_, d)| d <= tol).min_by_key(|&(_, d)| d);
    match best {
        Some((t, _)) => (t, Some(t)),
        None => (sample, None),
    }
}
