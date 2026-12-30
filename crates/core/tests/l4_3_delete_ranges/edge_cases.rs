//! Boundary, validation, and undo tests for `transcript::delete_ranges`.

use super::*;

// Catches: an empty list (or only empty ranges) making a step that changes something.
#[test]
fn no_ranges_is_no_edit() {
    let dir = TempDir::new("none");
    let doc = doc_from(&store(&dir.0), &ramp_stereo());
    let e = delete_ranges(&doc, &[], Crossfades::NONE, LABEL).unwrap();
    assert!(e.is_noop());
    assert_eq!(e.label, LABEL);
    assert_eq!(e.state.len_frames(), 96_000);
    let e = delete_ranges(&doc, &[5_000..5_000, 7_000..7_000], Crossfades::NONE, LABEL).unwrap();
    assert!(e.is_noop());
    assert_eq!(e.state.len_frames(), 96_000);
}

// Catches: an empty range among real ones changing the result or the change frame.
#[test]
fn empty_ranges_are_skipped() {
    let dir = TempDir::new("skip");
    let doc = doc_from(&store(&dir.0), &ramp_stereo());
    let with_empty = [500..500, 1_000..2_000, 10_000..12_000, 30_000..30_500];
    let e = delete_ranges(&doc, &with_empty, Crossfades::NONE, LABEL).unwrap();
    assert_eq!(e.change, Change::LengthFrom { frame: 1_000 });
    assert_eq!(bits(&content(&e.state)), bits(&content(&by_hand(&doc, &fillers(), Crossfades::NONE))));
}

// Catches: overlapping ranges cut twice (removing audio outside both), or touching ranges refused.
#[test]
fn overlapping_ranges_are_refused() {
    let dir = TempDir::new("overlap");
    let doc = doc_from(&store(&dir.0), &ramp_stereo());
    let r = delete_ranges(&doc, &[2_000..4_000, 1_000..3_000], Crossfades::NONE, LABEL);
    assert!(matches!(r, Err(EditError::Unsupported(_))), "{r:?}");
    let e = delete_ranges(&doc, &[1_000..2_000, 2_000..3_000], Crossfades::NONE, LABEL).unwrap();
    assert_eq!(e.state.len_frames(), 96_000 - 2_000);
}

// Catches: a range past the end being clamped or ignored instead of refused.
#[test]
fn a_range_past_the_end_is_refused() {
    let dir = TempDir::new("past-end");
    let doc = doc_from(&store(&dir.0), &ramp_stereo());
    let r = delete_ranges(&doc, &[1_000..2_000, 95_000..97_000], Crossfades::NONE, LABEL);
    assert!(matches!(r, Err(EditError::OutOfRange { .. })), "{r:?}");
}

// Catches: undo of the step not giving back the original samples exactly.
#[test]
fn undo_is_bit_identical() {
    let dir = TempDir::new("undo");
    let data = ramp_stereo();
    let doc = doc_from(&store(&dir.0), &data);
    let mut h = History::new(doc, u64::MAX);
    let e = delete_ranges(h.current(), &fillers(), Crossfades::default(), LABEL).unwrap();
    h.push_edit(e);
    let undone = h.undo().unwrap();
    assert_eq!(bits(&content(&undone)), bits(&data));
}
