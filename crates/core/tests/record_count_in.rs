//! Roadmap C202 (core only): the count-in before a Record. The pre-roll length, the frame the
//! recording really begins at, and the clicks to sound, all from the click grid's own maths.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use wavcraft_core::metronome::record_count_in::{
    CountInError, MAX_COUNT_IN_BARS, RecordCountIn, RecordPlan, check_track, plan_record_count_in, pre_roll_frames,
};
use wavcraft_core::metronome::{Click, ClickTrack};
use wavcraft_core::tempo::Tempo;

#[path = "record_count_in/planning.rs"]
mod planning;
#[path = "record_count_in/validation.rs"]
mod validation;

/// Construct a [`ClickTrack`] for the given tempo, meter, and sample rate.
fn track(bpm: f64, n: u32, d: u32, rate: u32) -> ClickTrack {
    ClickTrack::new(Tempo::new(bpm, n, d).unwrap(), rate)
}

/// Build an enabled [`RecordCountIn`] for `bars` bars.
fn on(bars: u32) -> RecordCountIn {
    RecordCountIn { bars, on_record: true }
}

/// Extract click frame positions from `p`.
fn frames(p: &RecordPlan) -> Vec<u64> {
    p.clicks.iter().map(|c| c.frame).collect()
}

/// Extract click accent flags from `p`.
fn accents(p: &RecordPlan) -> Vec<bool> {
    p.clicks.iter().map(|c| c.accent).collect()
}
