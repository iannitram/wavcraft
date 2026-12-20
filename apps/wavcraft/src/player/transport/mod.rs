//! Playback transport controls, audio replacement across edits, speed/seek/pause/resume and metering queries.

mod audio;
mod controls;
mod playback;
mod queries;

/// The slowest play speed (a crawl); anything below is raised to it.
const MIN_SPEED: f64 = 0.05;
