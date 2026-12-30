//! A324: snap to the attached video's frame rate (core only). Maps a video's frame rate to the
//! nearest SMPTE rate the base offers and snaps a time to that rate's frames.

use wavcraft_core::smpte::SmpteRate;
use wavcraft_core::video_snap::{
    MAX_SECONDS, RATE_TOLERANCE, SNAP_SAMPLE_RATE, VideoSnapError, rate_from_fps, rate_from_ratio, snap_time_to_rate, snap_time_to_video,
    time_format_for,
};
use wavcraft_core::view::TimeFormat;

#[path = "video_snap/rates.rs"]
mod rates;
#[path = "video_snap/snapping.rs"]
mod snapping;

const GRID: f64 = 96_000.0;

/// A snapped time as a whole number of samples at 96 kHz.
fn grid(x: f64) -> i64 {
    (x * GRID).round() as i64
}

/// The text of a refusal, or "OK" with the value.
fn msg<T: std::fmt::Debug>(r: Result<T, VideoSnapError>) -> String {
    match r {
        Ok(v) => format!("OK {v:?}"),
        Err(e) => e.0,
    }
}

/// Format the expected out-of-tolerance error message for `fps`.
fn too_far(fps: &str) -> String {
    format!("no SMPTE rate is within 0.125 fps of {fps} fps (24, 25, 29.97, 30 and 59.94 are offered)")
}
