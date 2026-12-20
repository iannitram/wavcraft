//! Parameter indices and descriptors for the four-band Multiband Compressor.

use crate::effects::ParamDesc;

pub mod multiband {
    pub const LOW: usize = 0;
    pub const MID: usize = 1;
    pub const HIGH: usize = 2;
    /// Band `b` (0..4) settings start at `BAND + b * STRIDE`: threshold, gain, ratio, attack,
    /// release, solo, bypass.
    pub const BAND: usize = 3;
    pub const STRIDE: usize = 7;
    pub const LIMIT_BYPASS: usize = 31;
    pub const LIMIT_THRESHOLD: usize = 32;
    pub const LIMIT_MARGIN: usize = 33;
    pub const LIMIT_ATTACK: usize = 34;
    pub const LIMIT_RELEASE: usize = 35;
    pub const OUTPUT_GAIN: usize = 36;
    pub const BRICKWALL: usize = 37;
    pub const SPECTRUM_INPUT: usize = 38;
    pub const LINK_BANDS: usize = 39;
}

macro_rules! band_params {
    ($t:literal, $g:literal, $r:literal, $a:literal, $rl:literal, $s:literal, $b:literal, $n:literal) => {
        [
            ParamDesc::db($t, concat!("Band ", $n, " Threshold"), -60.0, 0.0, 0.0),
            ParamDesc::db($g, concat!("Band ", $n, " Gain"), -18.0, 18.0, 0.0),
            ParamDesc::number($r, concat!("Band ", $n, " Ratio"), 1.0, 30.0, 2.0, "x:1"),
            ParamDesc::time($a, concat!("Band ", $n, " Attack"), 0.0, 500.0, 10.0, "ms"),
            ParamDesc::time($rl, concat!("Band ", $n, " Release"), 0.0, 5000.0, 100.0, "ms"),
            ParamDesc::choice($s, concat!("Band ", $n, " Solo"), &["off", "on"], 0),
            ParamDesc::choice($b, concat!("Band ", $n, " Bypass"), &["off", "on"], 0),
        ]
    };
}

pub(super) static MULTIBAND_PARAMS: [ParamDesc; 40] = {
    const B1: [ParamDesc; 7] =
        band_params!("b1_threshold_db", "b1_gain_db", "b1_ratio", "b1_attack_ms", "b1_release_ms", "b1_solo", "b1_bypass", "1");
    const B2: [ParamDesc; 7] =
        band_params!("b2_threshold_db", "b2_gain_db", "b2_ratio", "b2_attack_ms", "b2_release_ms", "b2_solo", "b2_bypass", "2");
    const B3: [ParamDesc; 7] =
        band_params!("b3_threshold_db", "b3_gain_db", "b3_ratio", "b3_attack_ms", "b3_release_ms", "b3_solo", "b3_bypass", "3");
    const B4: [ParamDesc; 7] =
        band_params!("b4_threshold_db", "b4_gain_db", "b4_ratio", "b4_attack_ms", "b4_release_ms", "b4_solo", "b4_bypass", "4");
    let mut p = [ParamDesc::frequency("low_hz", "Crossover Low", 20.0, 22000.0, 120.0); 40];
    p[multiband::MID] = ParamDesc::frequency("mid_hz", "Crossover Mid", 20.0, 22000.0, 2000.0);
    p[multiband::HIGH] = ParamDesc::frequency("high_hz", "Crossover High", 20.0, 22000.0, 10000.0);
    let mut i = 0;
    while i < 7 {
        p[multiband::BAND + i] = B1[i];
        p[multiband::BAND + multiband::STRIDE + i] = B2[i];
        p[multiband::BAND + 2 * multiband::STRIDE + i] = B3[i];
        p[multiband::BAND + 3 * multiband::STRIDE + i] = B4[i];
        i += 1;
    }
    p[multiband::LIMIT_BYPASS] = ParamDesc::choice("limit_bypass", "Limiter Bypass", &["off", "on"], 0);
    p[multiband::LIMIT_THRESHOLD] = ParamDesc::db("limit_threshold_db", "Limiter Threshold", -60.0, 0.0, 0.0);
    p[multiband::LIMIT_MARGIN] = ParamDesc::db("limit_margin_db", "Limiter Margin", -60.0, 0.0, 0.0);
    p[multiband::LIMIT_ATTACK] = ParamDesc::time("limit_attack_ms", "Limiter Attack", 0.0, 500.0, 4.0, "ms");
    p[multiband::LIMIT_RELEASE] = ParamDesc::time("limit_release_ms", "Limiter Release", 0.0, 5000.0, 500.0, "ms");
    p[multiband::OUTPUT_GAIN] = ParamDesc::db("output_gain_db", "Output Gain", -18.0, 18.0, 0.0);
    p[multiband::BRICKWALL] = ParamDesc::choice("brickwall", "Brickwall Limiter", &["off", "on"], 0);
    p[multiband::SPECTRUM_INPUT] = ParamDesc::choice("spectrum_on_input", "Spectrum on Input", &["off", "on"], 0);
    p[multiband::LINK_BANDS] = ParamDesc::choice("link_bands", "Link Band Controls", &["off", "on"], 0);
    p
};
