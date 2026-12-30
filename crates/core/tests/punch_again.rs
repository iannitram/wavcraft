//! Punch Again (C041): the last completed punch range is remembered and re-armed on a `Punch`.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use soundcraft_model::time::Range;
use wavcraft_core::mtpunch::PunchAgain;
use wavcraft_core::mtrecord::Punch;

#[path = "punch_again/rearm_and_clear.rs"]
mod rearm_and_clear;
#[path = "punch_again/record.rs"]
mod record;

const PREROLL: i64 = 96_000;

/// Create a [`Punch`] configured with the default preroll.
fn punch() -> Punch {
    Punch::new(PREROLL)
}

/// Build a [`PunchAgain`] with `from..to` already recorded.
fn remembered(from: i64, to: i64) -> PunchAgain {
    let mut m = PunchAgain::new();
    m.record(from, to).unwrap();
    m
}
