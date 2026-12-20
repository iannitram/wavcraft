//! Guitar Suite parameter indices, choice labels, and descriptors.

use super::super::ParamDesc;

pub const COMP_AMOUNT: usize = 0;
pub const COMP_BYPASS: usize = 1;
pub const FILTER: usize = 2;
pub const FILTER_TYPE: usize = 3;
pub const FILTER_FREQ: usize = 4;
pub const FILTER_RES: usize = 5;
pub const FILTER_BYPASS: usize = 6;
pub const DIST_TYPE: usize = 7;
pub const DIST_AMOUNT: usize = 8;
pub const DIST_BYPASS: usize = 9;
pub const BOX: usize = 10;
pub const BOX_BYPASS: usize = 11;
pub const MIX: usize = 12;

pub const FILTERS: [&str; 7] = ["Retro", "Rez", "Talkbox A", "Talkbox E", "Talkbox I", "Talkbox O", "Talkbox U"];
pub const FILTER_TYPES: [&str; 3] = ["Lowpass", "Highpass", "Bandpass"];
pub const DISTORTIONS: [&str; 3] = ["Garage Fuzz", "Smooth Overdrive", "Straight Fuzz"];
pub const BOXES: [&str; 15] = [
    "Classic British Stack",
    "Classic American Combo",
    "Clean American Jazz",
    "Classic Warm",
    "Bass Cabinet",
    "Dual Chorus",
    "1960's American",
    "1970's Hard Rock",
    "Deep 4x12",
    "Non-Amp: Clock Radio",
    "Non-Amp: Metal Bowl",
    "Non-Amp: Tin Can",
    "Special Fx: Glassy High End",
    "Special Fx: Sharp Transients",
    "Special Fx: Resonant Tone Sweeps",
];

pub(super) const PARAMS: [ParamDesc; 13] = [
    ParamDesc::percent("comp_amount", "Compressor Amount", 0.0, 100.0, 50.0),
    ParamDesc::choice("comp_bypass", "Compressor Bypass", &["off", "on"], 1),
    ParamDesc::choice("filter", "Filter", &FILTERS, 0),
    ParamDesc::choice("filter_type", "Type", &FILTER_TYPES, 0),
    ParamDesc::frequency("filter_hz", "Frequency", 20.0, 20000.0, 1000.0),
    ParamDesc::percent("filter_res", "Resonance", 0.0, 100.0, 20.0),
    ParamDesc::choice("filter_bypass", "Filter Bypass", &["off", "on"], 1),
    ParamDesc::choice("dist_type", "Distortion Type", &DISTORTIONS, 0),
    ParamDesc::percent("dist_amount", "Distortion Amount", 0.0, 100.0, 0.0),
    ParamDesc::choice("dist_bypass", "Distortion Bypass", &["off", "on"], 1),
    ParamDesc::choice("box", "Box", &BOXES, 0),
    ParamDesc::choice("box_bypass", "Amplifier Bypass", &["off", "on"], 1),
    ParamDesc::percent("mix", "Mix", 0.0, 100.0, 100.0),
];
