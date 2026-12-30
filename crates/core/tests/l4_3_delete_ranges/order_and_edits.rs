//! History step, ordering, crossfade, and splice continuity tests for `delete_ranges`.

use super::*;

// Catches: each range pushed as its own step, or the label not passed through.
#[test]
fn removing_all_fillers_is_one_history_step() {
    let dir = TempDir::new("one-step");
    let doc = doc_from(&store(&dir.0), &ramp_stereo());
    let mut h = History::new(doc, u64::MAX);
    let before = h.steps().len();
    let e = delete_ranges(h.current(), &fillers(), Crossfades::NONE, LABEL).unwrap();
    assert_eq!(e.label, LABEL);
    h.push_edit(e);
    assert_eq!(h.steps().len(), before + 1);
    assert_eq!(h.steps()[before].label(), LABEL);
}

// Catches: cuts applied first to last (later ranges then cut the wrong frames), or not through
// `edit::delete` on every channel.
#[test]
fn the_result_equals_three_deletes_last_to_first() {
    let dir = TempDir::new("equal");
    let doc = doc_from(&store(&dir.0), &ramp_stereo());
    let e = delete_ranges(&doc, &fillers(), Crossfades::NONE, LABEL).unwrap();
    assert_eq!(e.state.len_frames(), 96_000 - 3_500);
    assert_eq!(bits(&content(&e.state)), bits(&content(&by_hand(&doc, &fillers(), Crossfades::NONE))));
}

// Catches: the crossfades argument ignored (Crossfades::NONE used inside).
#[test]
fn the_crossfades_given_are_used() {
    let dir = TempDir::new("xf");
    let doc = doc_from(&store(&dir.0), &ramp_stereo());
    let xf = Crossfades::default();
    let e = delete_ranges(&doc, &fillers(), xf, LABEL).unwrap();
    assert_eq!(bits(&content(&e.state)), bits(&content(&by_hand(&doc, &fillers(), xf))));
    assert_ne!(bits(&content(&e.state)), bits(&content(&by_hand(&doc, &fillers(), Crossfades::NONE))));
}

// Catches: ranges used in the order given instead of sorted by start first.
#[test]
fn ranges_in_any_order_give_the_same_result() {
    let dir = TempDir::new("order");
    let doc = doc_from(&store(&dir.0), &ramp_stereo());
    let shuffled = [30_000..30_500, 1_000..2_000, 10_000..12_000];
    let e = delete_ranges(&doc, &shuffled, Crossfades::NONE, LABEL).unwrap();
    assert_eq!(bits(&content(&e.state)), bits(&content(&by_hand(&doc, &fillers(), Crossfades::NONE))));
}

// Catches: a click at a splice (the default 2 ms join crossfade not applied).
#[test]
fn no_click_at_any_filler_splice() {
    let dir = TempDir::new("click");
    let data = sine_1k();
    let doc = doc_from(&store(&dir.0), &data);
    let ranges = [24_000..26_400, 48_000..49_000, 72_013..73_500];
    let e = delete_ranges(&doc, &ranges, Crossfades::default(), LABEL).unwrap();
    let got = max_step(&content(&e.state)[0]);
    let clean = max_step(&data[0]);
    assert!(got <= 1.035 * clean, "max step {got} against {clean} for the untouched sine");
}

// Catches: the change not starting at the lowest range, so the views redraw too little.
#[test]
fn the_change_starts_at_the_first_range() {
    let dir = TempDir::new("change");
    let doc = doc_from(&store(&dir.0), &ramp_stereo());
    let shuffled = [30_000..30_500, 10_000..12_000, 1_000..2_000];
    let e = delete_ranges(&doc, &shuffled, Crossfades::NONE, LABEL).unwrap();
    assert_eq!(e.change, Change::LengthFrom { frame: 1_000 });
}
