//! Stale finding rejection and post-delete cancellation safety for episode check fixes.

use std::sync::atomic::{AtomicBool, Ordering};

use wavcraft_core::check::{self, Finding, Kind};
use wavcraft_core::doc::DocState;
use wavcraft_core::doc::edit::{Crossfades, EditError};
use wavcraft_core::doc::history::History;
use wavcraft_core::store::Store;

use super::fixtures::every_fault;
use super::{TempDir, assert_same_bits, content, doc_from, of_kind, store};

/// Builds a tiny two-channel constant-value document of `frames` frames.
fn tiny_doc(s: &Store, frames: usize) -> DocState {
    doc_from(s, &[vec![0.5f32; frames], vec![0.25f32; frames]])
}

/// Constructs a synthetic [`Finding`] on channel 0 covering `start..end`.
fn stale(kind: Kind, start: u64, end: u64) -> Finding {
    Finding { kind, severity: check::Severity::Error, channel: Some(0), start, end, value: 0.0, excess_db: 0.0 }
}

#[test]
fn a_stale_finding_is_refused_and_changes_nothing() {
    let dir = TempDir::new("stale");
    let s = store(&dir);
    let doc = tiny_doc(&s, 1000);
    let original = content(&doc);
    let cancel = AtomicBool::new(false);
    for kind in [Kind::Clipping, Kind::DeadAir, Kind::DcOffset, Kind::LoudnessDrift] {
        let finding = stale(kind, 0, 10);
        let base = check::fix::suggest(&finding).unwrap_or_else(|| panic!("{kind:?}: no fix"));
        // Past the end, and reversed (empty once clamped).
        let (hi, lo) = (900u64, 500u64);
        for range in [2000..2500, 1000..1100, hi..lo, (hi + 4000)..(lo + 4000)] {
            let fix = check::fix::Fix { range: range.clone(), ..base.clone() };
            let err = check::fix::apply(&doc, &fix, Crossfades::default(), &cancel).err();
            assert!(
                matches!(err, Some(wavcraft_core::doc::edit::EditError::Unsupported(ref m)) if m.contains("scan again")),
                "{kind:?} {range:?}: {err:?}"
            );
        }
    }
    // A True peak fix past the end, too (its range is padded, but far enough away stays empty).
    let tp = Finding { excess_db: 1.0, ..stale(Kind::TruePeak, 5000, 5010) };
    let fix = check::fix::suggest(&tp).expect("a fix");
    assert!(check::fix::apply(&doc, &fix, Crossfades::default(), &cancel).is_err());
    assert_same_bits(&doc, &original, "stale findings");
}

/// A Delete cannot be stopped part way, so `apply_with_progress` checks the cancel flag again
/// after it. This test sets the flag from the progress callback at the 0.5 stage, which fires just
/// before the delete: the delete itself runs to the end, and the flag is read only after it, so
/// the cancel lands after the delete has completed and before the result is returned.
#[test]
fn a_cancel_after_a_delete_is_cancelled_pushes_no_step_and_changes_no_sample() {
    let dir = TempDir::new("cancel-after-delete");
    let s = store(&dir);
    let (ch0, ch1, _) = every_fault();
    let doc = doc_from(&s, &[ch0, ch1]);
    let original = content(&doc);
    let history = History::new(doc, u64::MAX);

    let report = check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("scan gives a report");
    let findings = of_kind(&report, Kind::DeadAir);
    assert_eq!(findings.len(), 1, "{findings:?}");
    let fix = check::fix::suggest(&findings[0]).expect("dead air suggests a fix");
    assert_eq!(fix.operation, check::fix::Operation::Delete);

    let before = history.steps().len();
    let cancel = AtomicBool::new(false);
    let mut stages = Vec::new();
    let edit = check::fix::apply_with_progress(history.current(), &fix, Crossfades::NONE, &cancel, &mut |p| {
        stages.push(p);
        if p == 0.5 {
            // The delete has not run yet; it will, and the flag is only read after it.
            cancel.store(true, Ordering::Relaxed);
        }
    });
    // Catches: a missing post-delete cancel check, which would return the delete's edit instead.
    assert!(matches!(edit, Err(EditError::Cancelled)), "{edit:?}");
    assert_eq!(stages, vec![0.0, 0.5], "the run stopped after the delete, before progress 1.0");
    // Catches: a cancelled Delete that still pushes its History step.
    assert_eq!(history.steps().len(), before, "a cancelled fix pushes no step");
    // Catches: a cancelled Delete that changed the audio anyway.
    let after = content(history.current());
    assert_eq!(after.len(), original.len(), "channel count");
    for (c, (got, want)) in after.iter().zip(original.iter()).enumerate() {
        assert_eq!(got.len(), want.len(), "channel {c} length");
        for (i, (a, b)) in got.iter().zip(want.iter()).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "channel {c} frame {i} is not bit-identical after a cancelled delete");
        }
    }
    // The findings list a rescan would give is unchanged: the dead air is still there to fix.
    let rescan = check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("rescan gives a report");
    assert_eq!(of_kind(&rescan, Kind::DeadAir).len(), 1, "the dead air is still found");
}
