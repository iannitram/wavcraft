//! Parameter indices, constants, and descriptors for Dynamics Processing.

use crate::effects::ParamDesc;

pub mod dynproc {
    /// How many thresholds the curve has (1 to 4); segments are one more.
    pub const POINTS: usize = 0;
    /// Thresholds T1 > T2 > ... (dB), at `THRESHOLD + k`.
    pub const THRESHOLD: usize = 1;
    /// Segment `s` (0 is above T1, `s` is below T`s`): type at `SEGMENT + 2 * s`, ratio next.
    pub const SEGMENT: usize = 5;
    pub const SPLINE: usize = 15;
    pub const MAKEUP: usize = 16;
    pub const LOOKAHEAD: usize = 17;
    pub const NOISE_GATING: usize = 18;
    pub const INPUT_GAIN: usize = 19;
    pub const LD_ATTACK: usize = 20;
    pub const LD_RELEASE: usize = 21;
    pub const DETECTOR: usize = 22;
    pub const OUTPUT_GAIN: usize = 23;
    pub const GP_ATTACK: usize = 24;
    pub const GP_RELEASE: usize = 25;
    pub const LINK: usize = 26;
    pub const LOW_CUT: usize = 27;
    pub const HIGH_CUT: usize = 28;
    /// Segment types.
    pub const NEUTRAL: f64 = 0.0;
    pub const COMPRESSOR: f64 = 1.0;
    pub const EXPANDER: f64 = 2.0;
    /// A ratio at or above this is "Infinite".
    pub const INFINITE: f64 = 1000.0;
}

const SEG_TYPES: &[&str] = &["Neutral", "Compressor", "Expander"];

pub(super) static DYNPROC_PARAMS: [ParamDesc; 29] = [
    ParamDesc::number("points", "Thresholds", 1.0, 4.0, 1.0, ""),
    ParamDesc::db("t1_db", "Threshold 1", -100.0, 0.0, -20.0),
    ParamDesc::db("t2_db", "Threshold 2", -100.0, 0.0, -40.0),
    ParamDesc::db("t3_db", "Threshold 3", -100.0, 0.0, -60.0),
    ParamDesc::db("t4_db", "Threshold 4", -100.0, 0.0, -80.0),
    ParamDesc::choice("s0_type", "Segment 1 Type", SEG_TYPES, 0),
    ParamDesc::number("s0_ratio", "Segment 1 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("s1_type", "Segment 2 Type", SEG_TYPES, 0),
    ParamDesc::number("s1_ratio", "Segment 2 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("s2_type", "Segment 3 Type", SEG_TYPES, 0),
    ParamDesc::number("s2_ratio", "Segment 3 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("s3_type", "Segment 4 Type", SEG_TYPES, 0),
    ParamDesc::number("s3_ratio", "Segment 4 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("s4_type", "Segment 5 Type", SEG_TYPES, 0),
    ParamDesc::number("s4_ratio", "Segment 5 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("spline", "Spline Curves", &["off", "on"], 0),
    ParamDesc::db("makeup_db", "Make-Up Gain", -40.0, 40.0, 0.0),
    ParamDesc::time("lookahead_ms", "Look-Ahead Time", 0.0, 500.0, 3.0, "ms"),
    ParamDesc::choice("noise_gating", "Noise Gating (if expanding more than 50:1)", &["off", "on"], 0),
    ParamDesc::db("input_gain_db", "Level Detector Input Gain", -40.0, 40.0, 0.0),
    ParamDesc::time("ld_attack_ms", "Level Detector Attack Time", 0.0, 500.0, 1.0, "ms"),
    ParamDesc::time("ld_release_ms", "Level Detector Release Time", 0.0, 2000.0, 100.0, "ms"),
    ParamDesc::choice("detector", "Level Detector", &["Peak", "RMS"], 1),
    ParamDesc::db("output_gain_db", "Gain Processor Output Gain", -40.0, 40.0, 0.0),
    ParamDesc::time("gp_attack_ms", "Gain Processor Attack Time", 0.0, 500.0, 24.0, "ms"),
    ParamDesc::time("gp_release_ms", "Gain Processor Release Time", 0.0, 2000.0, 100.0, "ms"),
    ParamDesc::choice("link", "Link Channels", &["off", "on"], 0),
    ParamDesc::frequency("low_cut_hz", "Low Cutoff", 20.0, 24000.0, 20.0),
    ParamDesc::frequency("high_cut_hz", "High Cutoff", 20.0, 24000.0, 24000.0),
];
