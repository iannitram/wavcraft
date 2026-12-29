//! Parameter indices, descriptors, and parsed settings for Audition-style Studio Reverb.

use super::super::ParamDesc;

pub const ROOM_SIZE: usize = 0;
pub const DECAY_MS: usize = 1;
pub const EARLY_REFLECTIONS: usize = 2;
pub const WIDTH: usize = 3;
pub const HIGH_CUT_HZ: usize = 4;
pub const LOW_CUT_HZ: usize = 5;
pub const DAMPING: usize = 6;
pub const DIFFUSION: usize = 7;
pub const DRY: usize = 8;
pub const WET: usize = 9;

pub const PARAMS: &[ParamDesc] = &[
    ParamDesc::number("room_size", "Room Size", 1.0, 100.0, 70.0, ""),
    ParamDesc::time("decay_ms", "Decay", 200.0, 10_000.0, 2500.0, "ms"),
    ParamDesc::percent("early_reflections", "Early Reflections", 0.0, 100.0, 52.0),
    ParamDesc::number("width", "Width", 0.0, 100.0, 25.0, ""),
    ParamDesc::frequency("high_cut_hz", "High Frequency Cut", 20.0, 20_000.0, 13_800.0),
    ParamDesc::frequency("low_cut_hz", "Low Frequency Cut", 20.0, 4000.0, 880.0),
    ParamDesc::percent("damping", "Damping", 0.0, 100.0, 50.0),
    ParamDesc::percent("diffusion", "Diffusion", 0.0, 100.0, 50.0),
    ParamDesc::percent("dry", "Dry", 0.0, 100.0, 75.0),
    ParamDesc::percent("wet", "Wet", 0.0, 100.0, 25.0),
];

#[derive(Clone, Copy, Debug)]
pub(super) struct Settings {
    pub room_size: f64,
    pub decay_ms: f64,
    pub early_reflections: f64,
    pub width: f64,
    pub high_cut_hz: f64,
    pub low_cut_hz: f64,
    pub damping: f64,
    pub diffusion: f64,
    pub dry: f64,
    pub wet: f64,
}

fn at(params: &[f64], idx: usize, fallback: f64) -> f64 {
    params.get(idx).copied().filter(|v| v.is_finite()).unwrap_or(fallback)
}

impl Settings {
    pub(super) fn from_params(p: &[f64]) -> Self {
        Self {
            room_size: at(p, ROOM_SIZE, 70.0).clamp(1.0, 100.0),
            decay_ms: at(p, DECAY_MS, 2500.0).clamp(200.0, 10_000.0),
            early_reflections: at(p, EARLY_REFLECTIONS, 52.0).clamp(0.0, 100.0),
            width: at(p, WIDTH, 25.0).clamp(0.0, 100.0),
            high_cut_hz: at(p, HIGH_CUT_HZ, 13_800.0).clamp(20.0, 20_000.0),
            low_cut_hz: at(p, LOW_CUT_HZ, 880.0).clamp(20.0, 4000.0),
            damping: at(p, DAMPING, 50.0).clamp(0.0, 100.0),
            diffusion: at(p, DIFFUSION, 50.0).clamp(0.0, 100.0),
            dry: at(p, DRY, 75.0).clamp(0.0, 100.0),
            wet: at(p, WET, 25.0).clamp(0.0, 100.0),
        }
    }
}
