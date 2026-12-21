//! Ruler tick step and nearest-tick calculations for snapping.

/// Pixels the ruler leaves for one labelled (major) tick.
pub const MAJOR_TICK_PX: f64 = 110.0;

/// The major tick step in seconds at this zoom: what the ruler labels.
pub fn major_step(frames_per_px: f64, sample_rate: u32) -> f64 {
    ruler_step(frames_per_px / f64::from(sample_rate.max(1)) * MAJOR_TICK_PX)
}

/// How many minor ticks one `major` step is divided into (10 for 1, 4 for 2, 5 for 5, ...).
pub fn minor_divisions(major: f64) -> u32 {
    const DIVISIONS: [(f64, u32); 19] = [
        (0.001, 10),
        (0.002, 4),
        (0.005, 5),
        (0.01, 10),
        (0.02, 4),
        (0.05, 5),
        (0.1, 10),
        (0.2, 4),
        (0.5, 5),
        (1.0, 10),
        (2.0, 4),
        (5.0, 5),
        (10.0, 10),
        (30.0, 6),
        (60.0, 6),
        (120.0, 4),
        (300.0, 5),
        (600.0, 5),
        (1800.0, 6),
    ];
    DIVISIONS.iter().find(|(m, _)| *m == major).map_or(6, |&(_, n)| n)
}

/// The minor tick step in seconds for a `major` step.
pub fn minor_step(major: f64) -> f64 {
    major / f64::from(minor_divisions(major))
}

/// The smallest "round" number of seconds that is at least `min_seconds`: the ruler's tick step.
pub fn ruler_step(min_seconds: f64) -> f64 {
    const STEPS: [f64; 19] = [0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0];
    STEPS.iter().copied().find(|s| *s >= min_seconds).unwrap_or(3600.0)
}

/// The multiple of `step` seconds nearest `frame`, as a frame.
pub(super) fn tick_near(frame: u64, step: f64, sample_rate: u32) -> u64 {
    let rate = f64::from(sample_rate.max(1));
    let t = (frame as f64 / rate / step).round() * step;
    (t * rate).round().max(0.0) as u64
}

/// The ruler's major (labelled) tick nearest `frame` at this zoom.
pub fn ruler_tick_near(frame: u64, frames_per_px: f64, sample_rate: u32) -> u64 {
    tick_near(frame, major_step(frames_per_px, sample_rate), sample_rate)
}

/// The ruler's minor tick nearest `frame` at this zoom. Every major tick is also a minor tick.
pub fn ruler_minor_tick_near(frame: u64, frames_per_px: f64, sample_rate: u32) -> u64 {
    tick_near(frame, minor_step(major_step(frames_per_px, sample_rate)), sample_rate)
}
