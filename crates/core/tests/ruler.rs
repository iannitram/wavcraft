//! Row C083: the multitrack time ruler as a pure model (`wavcraft_core::ruler`). Every expected value
//! below was worked out by hand and checked against an independent python reference.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "ruler/format_labels.rs"]
mod format_labels;
#[path = "ruler/nice_step.rs"]
mod nice_step;
#[path = "ruler/ticks.rs"]
mod ticks;
#[path = "ruler/validation.rs"]
mod validation;

use wavcraft_core::ruler::{MAX_TICKS, Ruler, RulerError, RulerFormat, ruler_ticks};

use RulerFormat::{Decimal, MinSec};

/// Unwraps an `Ok` ruler result or panics with the unexpected error.
pub(crate) fn good<T>(r: Result<T, RulerError>) -> T {
    match r {
        Ok(v) => v,
        Err(e) => panic!("unexpected error: {e}"),
    }
}

/// Builds a [`Ruler`] for valid test inputs.
pub(crate) fn ruler(start: f64, end: f64, width: f64, spacing: f64, format: RulerFormat) -> Ruler {
    good(ruler_ticks(start, end, width, spacing, format))
}

/// Extracts tick positions in seconds from `r`.
pub(crate) fn times(r: &Ruler) -> Vec<f64> {
    r.ticks.iter().map(|t| t.seconds).collect()
}

/// Extracts major-tick flags from `r`.
pub(crate) fn majors(r: &Ruler) -> Vec<bool> {
    r.ticks.iter().map(|t| t.major).collect()
}

/// Extracts formatted tick label strings from `r`.
pub(crate) fn labels(r: &Ruler) -> Vec<String> {
    r.ticks.iter().map(|t| t.label.clone()).collect()
}

/// Converts string slices into owned `String`s for equality assertions.
pub(crate) fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// `true` for T and `false` for any other letter.
pub(crate) fn flags(s: &str) -> Vec<bool> {
    s.chars().map(|c| c == 'T').collect()
}

#[test]
fn the_largest_step_has_no_coarser_one_so_every_tick_is_major() {
    // 40,000,000 s over 1024 px at 128 px per label: the minimum step is exactly 5,000,000 s.
    let r = ruler(0.0, 40_000_000.0, 1024.0, 128.0, Decimal);
    assert_eq!(r.step, 5_000_000.0);
    assert_eq!(times(&r).len(), 9);
    assert_eq!(majors(&r), flags("TTTTTTTTT"));
    assert_eq!(labels(&r)[0], "0s");
    assert_eq!(labels(&r)[1], "5000000s");
    assert_eq!(labels(&r)[8], "40000000s");
    // 28,800 s (8 h): the minimum step is exactly 3600 s, the top of the clock table.
    let r = ruler(0.0, 28_800.0, 1024.0, 128.0, MinSec);
    assert_eq!(r.step, 3600.0);
    assert_eq!(majors(&r), flags("TTTTTTTTT"));
    assert_eq!(labels(&r), strs(&["0:00", "1:00:00", "2:00:00", "3:00:00", "4:00:00", "5:00:00", "6:00:00", "7:00:00", "8:00:00"]));
}

#[test]
fn a_range_too_wide_for_the_biggest_step_is_refused() {
    assert_eq!(ruler_ticks(0.0, 40_000_008.0, 1024.0, 128.0, Decimal), Err(RulerError::StepOutOfRange));
    assert_eq!(ruler_ticks(0.0, 28_808.0, 1024.0, 128.0, MinSec), Err(RulerError::StepOutOfRange));
    assert_eq!(ruler_ticks(0.0, 1.0e9, 1024.0, 128.0, Decimal), Err(RulerError::StepOutOfRange));
}

#[test]
fn the_tick_cap_is_2000_and_the_error_comes_before_any_allocation() {
    // One tick per second, minimum step exactly 1 s: n seconds make n + 1 ticks.
    let at = |n: f64| ruler_ticks(0.0, n, n, 1.0, Decimal);
    assert_eq!(good(at(1998.0)).ticks.len(), 1999);
    assert_eq!(good(at(1999.0)).ticks.len(), 2000);
    assert_eq!(at(2000.0), Err(RulerError::TooManyTicks));
    // A very wide screen or a very long range cannot slip past the cap.
    assert_eq!(ruler_ticks(0.0, 10.0, 1.0e12, 1.0, Decimal), Err(RulerError::TooManyTicks));
    assert_eq!(ruler_ticks(0.0, 1.0e9, 1.0e9, 1.0, MinSec), Err(RulerError::TooManyTicks));
}

#[test]
fn labels_are_never_closer_than_the_spacing_and_ticks_stay_in_range() {
    let cases = [
        (0.0, 10.0, 800.0, 80.0, Decimal),
        (0.0, 3600.0, 1200.0, 90.0, MinSec),
        (5.5, 6.5, 500.0, 60.0, MinSec),
        (100.0, 100.01, 900.0, 70.0, Decimal),
        (0.0, 20_000.0, 1500.0, 100.0, MinSec),
        (12.0, 4000.0, 777.0, 55.0, Decimal),
    ];
    for (i, (start, end, width, spacing, format)) in cases.into_iter().enumerate() {
        let r = ruler(start, end, width, spacing, format);
        let px_per_step = r.step / (end - start) * width;
        assert!(px_per_step >= spacing * (1.0 - 1.0 / 1_073_741_824.0), "case {i}: {px_per_step} px per step");
        assert!(!r.ticks.is_empty() && r.ticks.len() <= MAX_TICKS, "case {i}");
        for (j, tick) in r.ticks.iter().enumerate() {
            assert!(tick.seconds >= start - 1.0e-6 && tick.seconds <= end + 1.0e-6, "case {i} tick {j}");
            assert!(!tick.label.is_empty(), "case {i} tick {j}");
        }
        for (j, pair) in r.ticks.windows(2).enumerate() {
            assert!(pair[1].seconds > pair[0].seconds, "case {i} pair {j}");
        }
    }
}
