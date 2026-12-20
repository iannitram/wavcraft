//! Graph data and coordinate mapping for the Noise Reduction dialog.

use wavcraft_core::effects::threshold_curve_db;
use wavcraft_core::noise::NoisePrint;

/// The graph's size in points.
pub(super) const GRAPH_W: f32 = 360.0;
pub(super) const GRAPH_H: f32 = 140.0;
/// The graph's level range in dB, and its lowest frequency in Hz.
const TOP_DB: f64 = 0.0;
const BOTTOM_DB: f64 = -120.0;
const LOW_HZ: f64 = 20.0;

/// The two lines of the graph, one value per FFT bin each (bin 0 is DC).
#[derive(Debug, Clone, PartialEq)]
pub struct GraphData {
    pub sample_rate: u32,
    pub print_db: Vec<f64>,
    pub threshold_db: Vec<f64>,
}

/// The lines for `print` at the FFT size in `params`; None without a usable print.
pub fn graph_data(print: Option<&NoisePrint>, params: &[f64]) -> Option<GraphData> {
    let print = print?;
    // `magnitudes` reads the print's channel; an empty print has none to read.
    if print.density.first().is_none_or(|d| d.is_empty()) {
        return None;
    }
    let threshold_db = threshold_curve_db(print, 0, params);
    if threshold_db.is_empty() {
        return None;
    }
    let n = (threshold_db.len() - 1) * 2;
    let print_db = print.magnitudes(0, n).iter().map(|&m| 20.0 * f64::from(m).max(1e-12).log10()).collect();
    Some(GraphData { sample_rate: print.sample_rate, print_db, threshold_db })
}

/// Where a value falls on the graph, as points from its left edge, or None if it cannot be drawn.
pub(super) fn x_of(hz: f64, nyquist: f64) -> Option<f32> {
    if !hz.is_finite() || !nyquist.is_finite() || nyquist <= LOW_HZ || hz <= 0.0 {
        return None;
    }
    let t = ((hz.max(LOW_HZ) / LOW_HZ).ln() / (nyquist / LOW_HZ).ln()).clamp(0.0, 1.0);
    Some(t as f32 * GRAPH_W)
}

pub(super) fn y_of(db: f64) -> f32 {
    let db = if db.is_finite() { db.clamp(BOTTOM_DB, TOP_DB) } else { BOTTOM_DB };
    ((TOP_DB - db) / (TOP_DB - BOTTOM_DB)) as f32 * GRAPH_H
}

/// The points of one line, bin 0 skipped, non-finite values dropped.
pub(super) fn line_points(db: &[f64], sample_rate: u32) -> Vec<(f32, f32)> {
    let bins = db.len().saturating_sub(1);
    if bins == 0 {
        return Vec::new();
    }
    let nyquist = f64::from(sample_rate) / 2.0;
    db.iter()
        .enumerate()
        .skip(1)
        .filter(|(_, v)| v.is_finite())
        .filter_map(|(k, &v)| Some((x_of(nyquist * k as f64 / bins as f64, nyquist)?, y_of(v))))
        .collect()
}
