//! `scan_with` cancellation, monotonic progress reporting (K1), and optional real-speech check.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use wavcraft_core::check::{self, Config, Report};
use wavcraft_core::document::StoreChannel;
use wavcraft_core::io::{self, OpenOptions};
use wavcraft_core::spectrogram::Samples;

use super::planted_faults::planted;
use super::{RATE, long_clean, scan};

/// `scan_with` over two slices, with every progress value it reports.
fn scan_with(ch0: &[f32], ch1: &[f32], cancel: &AtomicBool, mut on_progress: impl FnMut(f64)) -> Option<Report> {
    let cfg = Config::new(RATE);
    let (a, b): (&[f32], &[f32]) = (ch0, ch1);
    let sources: [&dyn Samples; 2] = [&a, &b];
    check::scan_with(&sources, &cfg, cancel, &mut on_progress)
}

#[test]
fn a_cancelled_scan_returns_none() {
    let (ch0, ch1, _) = planted();
    let cancel = AtomicBool::new(true);
    let calls = Cell::new(0u32);
    let report = scan_with(&ch0, &ch1, &cancel, |_| calls.set(calls.get() + 1));
    assert!(report.is_none(), "a scan cancelled before it starts gives no report");
    assert_eq!(calls.get(), 0, "a scan cancelled before it starts reports no progress");
}

#[test]
fn progress_rises_to_one() {
    let (ch0, ch1, _) = planted();
    let mut seen: Vec<f64> = Vec::new();
    let report = scan_with(&ch0, &ch1, &AtomicBool::new(false), |p| seen.push(p));
    assert!(report.is_some());
    assert!(!seen.is_empty(), "no progress reported");
    for w in seen.windows(2) {
        assert!(w[1] >= w[0], "progress went down: {} then {}", w[0], w[1]);
    }
    assert!(seen.iter().all(|p| (0.0..=1.0).contains(p)), "progress outside 0..=1");
    assert_eq!(seen.last().copied(), Some(1.0));
}

#[test]
fn scan_with_matches_scan() {
    let (ch0, ch1, _) = planted();
    let plain = scan(&ch0, &ch1);
    let with = scan_with(&ch0, &ch1, &AtomicBool::new(false), |_| {});
    assert_eq!(with, Some(plain));
}

#[test]
fn cancel_after_the_main_loop_stops_the_passes() {
    // The callback sets cancel at the first progress above 0.5 (the passes after the main loop);
    // the scan must stop with at most one more progress call.
    let (ch0, ch1) = long_clean();
    let cancel = AtomicBool::new(false);
    let mut after = None::<u32>;
    let report = scan_with(&ch0, &ch1, &cancel, |p| match after.as_mut() {
        Some(n) => *n += 1,
        None if p > 0.5 => {
            cancel.store(true, Ordering::Relaxed);
            after = Some(0);
        }
        None => {}
    });
    assert!(report.is_none(), "a scan cancelled in the passes gives no report");
    let after = after.unwrap_or_else(|| panic!("no progress above 0.5 was reported"));
    assert!(after <= 1, "{after} progress calls after cancel");
}

/// K2.5: a real clean speech file reports nothing. The file is not in the repo: its path is in
/// `WAVCRAFT_CLEAN_SPEECH`. Run it with the variable set, for example:
///
/// `WAVCRAFT_CLEAN_SPEECH=/path/clean.wav cargo test -p wavcraft-core --test episode_check -- --ignored a_real_clean_speech_file_reports_nothing`
#[test]
#[ignore = "needs a clean speech WAV: set WAVCRAFT_CLEAN_SPEECH to its path"]
fn a_real_clean_speech_file_reports_nothing() {
    let path = PathBuf::from(std::env::var_os("WAVCRAFT_CLEAN_SPEECH").expect("WAVCRAFT_CLEAN_SPEECH is not set"));
    let state = io::open(&path, &OpenOptions::default(), &mut |_| {}, &AtomicBool::new(false)).expect("the clean speech file opens");
    let cfg = Config::new(state.sample_rate());
    let channels: Vec<StoreChannel> = (0..state.channel_count()).map(|ch| StoreChannel::new(&state, ch)).collect();
    let refs: Vec<&dyn Samples> = channels.iter().map(|c| c as &dyn Samples).collect();
    let report = check::scan(&refs, &cfg);
    drop(refs);
    // A failed store read gives silence, which would pass as clean: fail on the read error instead.
    for c in channels {
        if let Some(e) = c.into_error() {
            panic!("reading the clean speech file from the store failed: {e}");
        }
    }
    assert!(!report.truncated);
    assert!(report.findings.is_empty(), "clean speech reported {:?}", report.findings);
}
