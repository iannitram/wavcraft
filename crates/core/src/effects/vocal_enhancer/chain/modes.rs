//! Fixed filter and compressor preset parameters for Vocal Enhancer modes.

use super::super::filter::Shape;
use Shape::{HighPass, LowPass, Peak};

/// One mode's fixed settings.
pub(super) struct Mode {
    /// Filters before the compressor, and after it.
    pub(super) before: &'static [Shape],
    /// Filters after the compressor.
    pub(super) after: &'static [Shape],
    /// Compressor threshold in dB.
    pub(super) threshold_db: f64,
    /// Compressor ratio.
    pub(super) ratio: f64,
    /// Compressor attack time in milliseconds.
    pub(super) attack_ms: f64,
    /// How fast the level detector falls.
    pub(super) detector_ms: f64,
    /// The highest level the detector reads.
    pub(super) ceiling: f64,
    /// Gain after the compressor, dB.
    pub(super) gain_db: f64,
    /// Sudden starts are softened.
    pub(super) soft: bool,
}

/// The three built-in Vocal Enhancer modes (Male, Female, Music).
pub(super) const MODES: [Mode; 3] = [
    Mode {
        before: &[HighPass(120.0, 0.841), Peak(2771.0, 0.909, 2.103), LowPass(16116.0, 0.561)],
        after: &[HighPass(105.0, 1.349)],
        threshold_db: -14.55,
        ratio: 5.26,
        attack_ms: 0.23,
        detector_ms: 0.0,
        ceiling: 1.0,
        gain_db: 4.0,
        soft: true,
    },
    Mode {
        before: &[HighPass(219.1, 0.78), Peak(4713.0, 0.912, 3.0), LowPass(15334.0, 0.561)],
        after: &[HighPass(156.9, 0.91)],
        threshold_db: -14.55,
        ratio: 5.26,
        attack_ms: 0.23,
        detector_ms: 0.0,
        ceiling: 1.0,
        gain_db: 4.0,
        soft: true,
    },
    Mode {
        before: &[HighPass(37.0, 1.21), HighPass(20.0, 0.29), Peak(2552.0, 0.4, -4.2), Peak(326.0, 1.09, 2.1)],
        after: &[],
        threshold_db: -9.556,
        ratio: 3.68,
        attack_ms: 3.36,
        detector_ms: 0.46,
        ceiling: f64::INFINITY,
        gain_db: -1.301,
        soft: false,
    },
];
