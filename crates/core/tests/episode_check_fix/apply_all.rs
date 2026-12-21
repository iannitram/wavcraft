//! Single-step fix application and bit-identical undo across suggested episode check kinds.

use std::sync::atomic::AtomicBool;

use wavcraft_core::check::{self, Kind};
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;

use super::fixtures::every_fault;
use super::{TempDir, assert_same_bits, content, doc_from, of_kind, store};

#[test]
fn each_fix_is_one_step_and_undo_is_bit_identical() {
    let dir = TempDir::new("apply");
    let s = store(&dir);
    for kind in [Kind::LoudnessDrift, Kind::DeadAir, Kind::Plosive, Kind::DcOffset, Kind::Clipping] {
        let (ch0, ch1, _) = every_fault();
        let doc = doc_from(&s, &[ch0, ch1]);
        let original = content(&doc);
        let mut history = History::new(doc, u64::MAX);

        let report = check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("scan gives a report");
        let findings = of_kind(&report, kind);
        assert_eq!(findings.len(), 1, "{kind:?}: {findings:?}");
        let finding = findings[0];
        let fix = check::fix::suggest(&finding).expect("the finding suggests a fix");
        assert!(check::fix::suggest(&finding).is_some());

        let before = history.steps().len();
        let edit = check::fix::apply(history.current(), &fix, Crossfades::NONE, &AtomicBool::new(false))
            .unwrap_or_else(|e| panic!("{kind:?}: apply failed: {e}"));
        history.push_edit(edit);
        assert_eq!(history.steps().len(), before + 1, "{kind:?}: one History step");
        if kind != Kind::DeadAir {
            assert_eq!(history.current().len_frames(), original[0].len() as u64, "{kind:?}: document length unchanged");
        }

        let rescan = check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("rescan gives a report");
        if kind == Kind::Clipping {
            // DeClipper rebuilds the true peak, above 1.0, so a rescan may still list the clip (it
            // clears only in the chain with the limiter, see `declip_then_limiter_clears_both`).
            // What this fix guarantees: the plateau is gone and the peak is above it.
            let after = content(history.current());
            let c = finding.channel.expect("a Clipping finding has a channel");
            let range = finding.start as usize..finding.end as usize;
            let (mut run, mut longest, mut top) = (0, 0, 0f32);
            let mut last = f32::NAN;
            for &x in &after[c][range] {
                run = if x == last { run + 1 } else { 1 };
                last = x;
                longest = longest.max(run);
                top = top.max(x.abs());
            }
            assert!(longest < 3, "a held run of {longest} identical samples remains");
            assert!(top > 1.0, "the repaired peak {top} is not above the plateau at 1.0");
        } else {
            assert!(of_kind(&rescan, kind).is_empty(), "{kind:?} remains after its fix: {:?}", of_kind(&rescan, kind));
        }

        assert!(history.undo().is_some(), "{kind:?}: undo");
        assert_same_bits(history.current(), &original, &format!("{kind:?}"));
    }
}
