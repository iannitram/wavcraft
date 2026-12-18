//! Parameter descriptors and helpers for the DeEsser effect.

use super::super::ParamDesc;

pub(super) const DEESS: &[ParamDesc] = &[
    ParamDesc::number("frequency_hz", "Center Frequency", 1000.0, 16000.0, 5000.0, "Hz"),
    ParamDesc::db("threshold_db", "Threshold", -80.0, 0.0, -30.0),
    ParamDesc::db("amount_db", "Amount", 0.0, 40.0, 10.0),
    ParamDesc::choice("mode", "Mode", &["Multiband", "Broadband"], 0),
    ParamDesc::number("bandwidth_hz", "Bandwidth", 0.0, 12000.0, 3000.0, "Hz"),
    ParamDesc::choice("sibilance_only", "Output Sibilance Only", &["off", "on"], 0),
];

/// Where the processed band starts: `center - bandwidth / 2` (the center alone for settings
/// without a bandwidth), kept between 500 Hz and 20 kHz.
pub(super) fn band_edge(p: &[f64]) -> f64 {
    (p[0] - p.get(4).copied().unwrap_or(0.0) / 2.0).clamp(500.0, 20_000.0)
}

/// Whether Output Sibilance Only is on.
pub(super) fn listen(p: &[f64]) -> bool {
    p.get(5).is_some_and(|v| *v >= 0.5)
}
