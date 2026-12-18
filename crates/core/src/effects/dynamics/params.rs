//! Parameter indices, descriptors and toggle helper for [`super::Dynamics`].

use super::super::ParamDesc;

pub(super) const GATE: usize = 0;
pub(super) const EXPAND: usize = 1;
pub(super) const COMP: usize = 2;
pub(super) const RATIO: usize = 3;
pub(super) const KNEE: usize = 4;
pub(super) const LIMIT: usize = 5;
pub(super) const ATTACK: usize = 6;
pub(super) const RELEASE: usize = 7;
pub(super) const LOOKAHEAD: usize = 8;
pub(super) const MAKEUP: usize = 9;
pub(super) const LINK: usize = 10;
pub const GATE_ON: usize = 11;
pub const AUTOGATE_DB: usize = 12;
pub const GATE_ATTACK: usize = 13;
pub const GATE_RELEASE: usize = 14;
pub const GATE_HOLD: usize = 15;
pub const COMP_ON: usize = 16;
pub const EXPAND_ON: usize = 17;
pub const LIMIT_ON: usize = 18;
pub const LIMIT_RELEASE: usize = 19;

pub(super) const PARAMS: &[ParamDesc] = &[
    ParamDesc::db("gate_db", "Expander threshold", -80.0, 0.0, -20.0),
    ParamDesc::number("expand_ratio", "Expander ratio", 1.0, 20.0, 1.0, ""),
    ParamDesc::db("comp_db", "Compressor threshold", -60.0, 0.0, -20.0),
    ParamDesc::number("comp_ratio", "Compressor ratio", 1.0, 20.0, 1.0, ""),
    ParamDesc::db("knee_db", "Knee", 0.0, 12.0, 0.0),
    ParamDesc::db("limit_db", "Limiter threshold", -60.0, 0.0, -1.0),
    ParamDesc::time("attack_ms", "Compressor attack", 0.1, 200.0, 1.0, "ms"),
    ParamDesc::time("release_ms", "Compressor release", 5.0, 2000.0, 50.0, "ms"),
    ParamDesc::time("lookahead_ms", "Lookahead", 0.0, 10.0, 0.0, "ms"),
    ParamDesc::db("makeup_db", "Makeup gain", -12.0, 24.0, 0.0),
    ParamDesc::choice("link", "Channels", &["linked", "per channel"], 0),
    ParamDesc::choice("gate_on", "AutoGate", &["off", "on"], 0),
    ParamDesc::db("autogate_db", "AutoGate threshold", -80.0, 0.0, -20.0),
    ParamDesc::time("gate_attack_ms", "AutoGate attack", 0.1, 200.0, 1.0, "ms"),
    ParamDesc::time("gate_release_ms", "AutoGate release", 1.0, 2000.0, 100.0, "ms"),
    ParamDesc::time("gate_hold_ms", "AutoGate hold", 0.1, 1000.0, 1.0, "ms"),
    ParamDesc::choice("comp_on", "Compressor", &["off", "on"], 0),
    ParamDesc::choice("expand_on", "Expander", &["off", "on"], 0),
    ParamDesc::choice("limit_on", "Limiter", &["off", "on"], 0),
    ParamDesc::time("limit_release_ms", "Limiter release", 5.0, 2000.0, 50.0, "ms"),
];

pub(super) fn on(p: &[f64], i: usize) -> bool {
    p.get(i).copied().unwrap_or(1.0) >= 0.5
}
