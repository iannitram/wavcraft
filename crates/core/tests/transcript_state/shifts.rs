//! Tests for `History::shifts_since` and `transcript::fold_shifts`.

use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::markers::Shift;
use wavcraft_core::transcript::{self, Transcript, Word};

use super::{TempDir, scanned_words, silent_doc};

// Catches: a delete made after the scan began not being recorded as a shift, or the scan not
// folding it (later words move earlier by the deleted length; the first word stays put).
#[test]
fn a_delete_after_the_scan_started_shifts_the_scanned_words() {
    let dir = TempDir::new("shifts-delete");
    let mut h = History::new(silent_doc(&dir, 100_000), u64::MAX);
    let start = h.current_id();
    let t = scanned_words();

    let e = edit::delete(h.current(), 20_000..25_000, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h.push_edit(e);

    let shifts = h.shifts_since(start).expect("the scan start is still in the history");
    assert_eq!(shifts, vec![Shift::Delete(20_000..25_000)]);
    assert_eq!(h.steps().last().and_then(|s| s.shift()), Some(&Shift::Delete(20_000..25_000)), "the step stores the shift it applied");

    let expected = Transcript::new(
        48_000,
        vec![
            Word { text: "one".to_string(), start: 10_000, end: 12_000 },
            Word { text: "two".to_string(), start: 25_000, end: 27_000 },
            Word { text: "three".to_string(), start: 45_000, end: 47_000 },
        ],
    );
    assert_eq!(transcript::fold_shifts(&t, &shifts), expected, "the later words moved down by the 5_000 deleted frames");
}

// Catches: an edit that keeps the length (an effect on a range) storing a shift it should not.
#[test]
fn an_edit_that_does_not_move_time_stores_no_shift() {
    let dir = TempDir::new("shifts-none");
    let mut h = History::new(silent_doc(&dir, 100_000), u64::MAX);
    let start = h.current_id();
    let e = edit::silence(h.current(), 20_000..25_000, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h.push_edit(e);
    assert_eq!(h.shifts_since(start), Some(vec![]), "a same-length edit stores no shift");
    assert_eq!(h.steps().last().and_then(|s| s.shift()), None, "the step has no shift");
}

// Catches: `shifts_since` guessing a shift for a step that is no longer in the history (a redo
// branch the next edit truncated) instead of saying so.
#[test]
fn shifts_since_an_unknown_step_is_none() {
    let dir = TempDir::new("shifts-unknown");
    let mut h = History::new(silent_doc(&dir, 100_000), u64::MAX);
    let start = h.current_id();
    let e = edit::delete(h.current(), 20_000..25_000, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h.push_edit(e);
    let dropped = h.current_id();
    assert_eq!(h.shifts_since(start), Some(vec![Shift::Delete(20_000..25_000)]), "a known step answers, so None below is a real answer");
    h.undo();
    let e = edit::silence(h.current(), 0..1_000, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h.push_edit(e);
    assert_eq!(h.shifts_since(dropped), None, "the redo branch holding that step is gone");
}

// Catches: `shifts_since` listing shifts out of order, or a fold not matching a one-at-a-time
// walk with `moved_by`.
#[test]
fn two_edits_fold_in_order() {
    let dir = TempDir::new("shifts-order");
    let mut h = History::new(silent_doc(&dir, 100_000), u64::MAX);
    let start = h.current_id();
    let t = scanned_words();

    let e = edit::delete(h.current(), 20_000..25_000, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h.push_edit(e);
    let e = edit::insert_silence(h.current(), 40_000, 1_000, Crossfades::NONE).unwrap();
    h.push_edit(e);

    let shifts = h.shifts_since(start).expect("the scan start is still in the history");
    assert_eq!(shifts, vec![Shift::Delete(20_000..25_000), Shift::Insert { at: 40_000, len: 1_000 }]);
    let one_by_one = t.moved_by(&shifts[0]).moved_by(&shifts[1]);
    assert_eq!(transcript::fold_shifts(&t, &shifts), one_by_one);
}
