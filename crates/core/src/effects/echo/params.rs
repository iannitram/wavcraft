//! Parameter indices, band center frequencies, and descriptors for the Echo effect.

use crate::effects::ParamDesc;

/// Indexes of the settings.
pub const LEFT_MS: usize = 0;
pub const RIGHT_MS: usize = 3;
/// The first of the eight band gains.
pub const EQ: usize = 6;
pub const LOCK: usize = 14;
pub const BOUNCE: usize = 15;
/// The band centres, as Audition labels them (in Hz).
pub const EQ_HZ: [f64; 8] = [86.0, 172.0, 344.0, 689.0, 1400.0, 3000.0, 7400.0, 22000.0];

/// Parameter table for Echo (delay in ms, feedback/level in %, EQ gains in dB, lock/bounce flags).
pub(super) const PARAMS: [ParamDesc; 16] = [
    ParamDesc::time("left_ms", "Left Delay Time", 1.0, 2000.0, 348.8, "ms"),
    ParamDesc::percent("left_feedback", "Left Feedback", 0.0, 100.0, 63.96),
    ParamDesc::percent("left_level", "Left Echo Level", 0.0, 100.0, 84.98),
    ParamDesc::time("right_ms", "Right Delay Time", 1.0, 2000.0, 232.6, "ms"),
    ParamDesc::percent("right_feedback", "Right Feedback", 0.0, 100.0, 63.96),
    ParamDesc::percent("right_level", "Right Echo Level", 0.0, 100.0, 84.98),
    ParamDesc::db("eq86", "86 Hz", -15.0, 15.0, -9.8),
    ParamDesc::db("eq172", "172 Hz", -15.0, 15.0, -9.9),
    ParamDesc::db("eq344", "344 Hz", -15.0, 15.0, -9.6),
    ParamDesc::db("eq689", "689 Hz", -15.0, 15.0, -9.5),
    ParamDesc::db("eq1k4", "1.4 kHz", -15.0, 15.0, -2.4),
    ParamDesc::db("eq3k", "3 kHz", -15.0, 15.0, -7.0),
    ParamDesc::db("eq7k4", "7.4 kHz", -15.0, 15.0, -1.1),
    ParamDesc::db("eq22k", "22 kHz", -15.0, 15.0, 0.0),
    ParamDesc::choice("lock", "Lock Left & Right", &["off", "on"], 0),
    ParamDesc::choice("bounce", "Echo Bounce", &["off", "on"], 0),
];
