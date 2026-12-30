//! Additional autosave marker recovery test cases.

use super::*;

#[test]
fn a_marker_only_step_comes_back_different_from_the_step_before_it() {
    let t = TempDir::new("markonly");
    let (dir, _) = crash(&t.0, history);
    let rec = recover(&dir, opts()).unwrap();
    assert_ne!(rec.steps[1].1.markers(), rec.steps[2].1.markers(), "Delete Marker changes the markers, not the audio");
    assert!(rec.steps[1].1.markers().iter().any(|k| k.id == 2), "the step before the delete still holds marker 2");
    assert!(rec.steps[2].1.markers().iter().all(|k| k.id != 2));
}

#[test]
fn the_next_marker_id_after_recovery_is_the_one_it_would_have_had() {
    let t = TempDir::new("nextid");
    let (dir, want) = crash(&t.0, history);
    assert_eq!(want[2].2, 3, "the original never reuses the deleted id 2");
    let rec = recover(&dir, opts()).unwrap();
    let got: Vec<u64> = rec.steps.iter().map(|(_, st)| next_id(st.markers())).collect();
    let want_ids: Vec<u64> = want.iter().map(|(_, _, n)| *n).collect();
    assert_eq!(got, want_ids, "ids stay unique across undo and redo");
}

#[test]
fn recovered_markers_stay_sorted_by_start_then_id() {
    let t = TempDir::new("sorted");
    let (dir, _) = crash(&t.0, history);
    let rec = recover(&dir, opts()).unwrap();
    let starts: Vec<(u64, u64)> = rec.steps[1].1.markers().iter().map(|k| (k.start, k.id)).collect();
    assert_eq!(starts, [(100, 0), (500, 1), (3_000, 2)]);
}

#[test]
fn a_journal_with_no_marker_lines_still_reads_with_no_markers() {
    let t = TempDir::new("old");
    let (dir, _) = crash(&t.0, history);
    let (before, after) = rewrite_journal(&dir, |lines| lines.into_iter().filter(|l| !l.starts_with("mark")).collect());
    assert!(before.lines().any(|l| l.starts_with("mark")), "the journal of a history with markers has marker lines");
    assert!(!after.lines().any(|l| l.starts_with("mark")));
    let rec = recover(&dir, opts()).unwrap();
    assert_eq!(rec.steps.len(), 3, "the steps are all there");
    assert!(rec.steps.iter().all(|(_, st)| st.markers().is_empty()), "an old journal recovers with no markers");
}

#[test]
fn a_history_without_markers_writes_no_marker_lines_and_recovers_with_none() {
    let t = TempDir::new("plain");
    let (dir, _) = crash(&t.0, |s| History::new(doc(s), u64::MAX));
    let text = std::fs::read_to_string(dir.join(JOURNAL_FILE)).unwrap();
    assert!(!text.lines().any(|l| l.starts_with("mark")), "nothing to record");
    let rec = recover(&dir, opts()).unwrap();
    assert!(rec.steps.iter().all(|(_, st)| st.markers().is_empty()));
}

#[test]
fn a_marker_line_naming_a_step_that_is_not_there_is_refused() {
    let t = TempDir::new("badstep");
    let (dir, _) = crash(&t.0, history);
    rewrite_journal(&dir, |mut lines| {
        let at = lines.iter().position(|l| l.starts_with("cursor ")).unwrap();
        lines.insert(at, "marks 99 1".to_string());
        lines.insert(at + 1, "mark 99 0 10 20 ghost".to_string());
        lines
    });
    let err = match recover(&dir, opts()) {
        Err(e) => e,
        Ok(_) => panic!("a journal whose marker names step 99 of 3 must not be recovered"),
    };
    assert!(matches!(err, RecoverError::Journal(_)), "{err}");
    assert!(err.to_string().contains("a marker names a step that is not there"), "{err}");
}
