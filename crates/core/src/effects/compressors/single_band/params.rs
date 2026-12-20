//! Parameter indices and descriptors for the Single-band and Tube-modeled compressors.

use crate::effects::ParamDesc;

pub mod comp {
    pub const THRESHOLD: usize = 0;
    pub const RATIO: usize = 1;
    pub const ATTACK: usize = 2;
    pub const RELEASE: usize = 3;
    pub const GAIN: usize = 4;
}

pub(super) static COMP_PARAMS: [ParamDesc; 5] = [
    ParamDesc::db("threshold_db", "Threshold", -60.0, 0.0, 0.0),
    ParamDesc::number("ratio", "Ratio", 1.0, 30.0, 1.0, "x:1"),
    ParamDesc::time("attack_ms", "Attack", 0.0, 500.0, 10.0, "ms"),
    ParamDesc::time("release_ms", "Release", 0.0, 5000.0, 100.0, "ms"),
    ParamDesc::db("gain_db", "Output Gain", -30.0, 30.0, 0.0),
];
