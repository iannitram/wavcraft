//! Transport unit tests and shared plan helpers.

use super::*;

mod play_order;
mod request_and_view;
mod seek_and_plan;
mod shuttle_and_scrub;

/// Creates a looping playback `Plan` from `start` to `end`.
fn looped(start: f64, end: f64) -> Plan {
    Plan { looping: true, ..Plan::new(start, end) }
}

/// Creates a playback `Plan` from `start` to `end` that skips `[a, b)`.
fn skipping(start: f64, end: f64, a: f64, b: f64) -> Plan {
    Plan { skip_start: a, skip_end: b, ..Plan::new(start, end) }
}
