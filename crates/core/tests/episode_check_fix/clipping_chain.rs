//! DeClipper chained with the true-peak limiter and held-level repair-limit behavior.

use std::sync::atomic::AtomicBool;

use wavcraft_core::check::{self, Kind};
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;

use super::fixtures::every_fault;
use super::{TempDir, apply_one, assert_same_bits, content, doc_from, frame, of_kind, rescan, store};

/// The Clipping finding clears only in a chain: DeClipper redraws the peak above 1.0 (the true
/// waveform), which the limiter then brings under the ceiling. Declip first, then the limiter (a
/// clipped plateau limited first would bend and DeClipper would find nothing to redraw).
#[test]
fn declip_then_limiter_clears_both() {
    let dir = TempDir::new("chain");
    let s = store(&dir);
    let (ch0, ch1, _) = every_fault();
    let doc = doc_from(&s, &[ch0, ch1]);
    let original = content(&doc);
    let mut history = History::new(doc, u64::MAX);

    let clips = of_kind(&rescan(&history), Kind::Clipping);
    assert_eq!(clips.len(), 1, "{clips:?}");
    apply_one(&mut history, &clips[0], Crossfades::default());
    let base = history.steps().len() - 1;
    let mut steps = 1;

    // The limiter fix for whatever true-peak findings the declip left, one at a time, rescanning.
    let mut remaining = of_kind(&rescan(&history), Kind::TruePeak);
    while let Some(finding) = remaining.first().copied() {
        steps += 1;
        assert!(steps < 12, "the limiter fixes do not converge: {remaining:?}");
        apply_one(&mut history, &finding, Crossfades::default());
        assert_eq!(history.current().len_frames(), original[0].len() as u64, "length unchanged");
        remaining = of_kind(&rescan(&history), Kind::TruePeak);
    }
    let end = rescan(&history);
    assert!(of_kind(&end, Kind::Clipping).is_empty(), "{:?}", of_kind(&end, Kind::Clipping));
    assert!(of_kind(&end, Kind::TruePeak).is_empty(), "{:?}", of_kind(&end, Kind::TruePeak));
    assert!(steps >= 2, "the limiter ran at least once");
    assert_eq!(history.steps().len(), base + steps, "one step per fix");

    for _ in 0..steps {
        assert!(history.undo().is_some(), "undo");
    }
    assert_same_bits(history.current(), &original, "chain undone");
}

#[test]
fn a_clipped_run_over_the_repair_limit_is_left_alone() {
    let dir = TempDir::new("held");
    let s = store(&dir);
    let (mut ch0, ch1, _) = every_fault();
    // The old fixture: 960 frames (3.00 to 3.02 s) held at full scale, a level and not a peak.
    ch0[frame(3.0) as usize..frame(3.02) as usize].fill(1.0);
    let doc = doc_from(&s, &[ch0, ch1]);
    let original = content(&doc);
    let mut history = History::new(doc, u64::MAX);

    let clips = of_kind(&rescan(&history), Kind::Clipping);
    assert_eq!(clips.len(), 1, "{clips:?}");
    assert_eq!((clips[0].start, clips[0].end), (frame(3.0), frame(3.02)));
    let fix = check::fix::suggest(&clips[0]).expect("a Clipping finding suggests DeClipper");
    assert_eq!(fix.label, "DeClipper");

    // DeClipper skips a held level (declip::MAX_REPAIR_RUN), so the edit is a no-op: "not
    // fixable". The caller checks `is_noop` and pushes no History step.
    let edit = check::fix::apply(history.current(), &fix, Crossfades::NONE, &AtomicBool::new(false)).expect("apply succeeds");
    assert!(edit.is_noop(), "a held level is not repaired");
    let before = history.steps().len();
    if !edit.is_noop() {
        history.push_edit(edit);
    }
    assert_eq!(history.steps().len(), before, "no History step");
    assert_same_bits(history.current(), &original, "held level");
}
