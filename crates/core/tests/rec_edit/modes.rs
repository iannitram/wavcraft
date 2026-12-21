//! Recording mode tests: insert, replace, one-channel targeting, and punch-in.

use super::{NONE, RecMode, RecTarget, content, plan, setup};
use wavcraft_core::doc::edit::Change;
use wavcraft_core::doc::rec_edit::apply_take;

#[test]
fn insert_puts_the_take_at_the_cursor_in_both_channels() {
    let s = setup("insert", 2, 5000, 2, 700);
    let p = plan(RecMode::Insert, RecTarget::Both, 1200, 0..0);
    p.check(&s.doc).unwrap();
    let edit = apply_take(&s.doc, &s.take, &p, NONE).unwrap();
    assert_eq!(edit.state.len_frames(), 5700);
    assert_eq!(edit.change, Change::LengthFrom { frame: 1200 });
    let out = content(&edit.state);
    for (c, o) in out.iter().enumerate() {
        assert_eq!(o[..1200], s.doc_data[c][..1200], "before the cursor is untouched");
        assert_eq!(o[1200..1900], s.take_data[c][..], "the take");
        assert_eq!(o[1900..], s.doc_data[c][1200..], "after the cursor moves along unchanged");
    }
}

#[test]
fn insert_at_the_end_appends() {
    let s = setup("append", 1, 3000, 1, 500);
    let edit = apply_take(&s.doc, &s.take, &plan(RecMode::Insert, RecTarget::Both, 3000, 0..0), NONE).unwrap();
    let out = content(&edit.state);
    assert_eq!(out[0][..3000], s.doc_data[0][..]);
    assert_eq!(out[0][3000..], s.take_data[0][..]);
}

#[test]
fn replace_over_a_selection_swaps_it_for_the_take() {
    let s = setup("replace", 2, 5000, 2, 900);
    let p = plan(RecMode::Replace, RecTarget::Both, 1000, 1000..2000);
    let edit = apply_take(&s.doc, &s.take, &p, NONE).unwrap();
    assert_eq!(edit.state.len_frames(), 5000 - 1000 + 900);
    let out = content(&edit.state);
    for (c, o) in out.iter().enumerate() {
        assert_eq!(o[..1000], s.doc_data[c][..1000]);
        assert_eq!(o[1000..1900], s.take_data[c][..]);
        assert_eq!(o[1900..], s.doc_data[c][2000..]);
    }
}

#[test]
fn replace_at_a_cursor_overwrites_for_the_takes_length_and_keeps_the_length() {
    let s = setup("overwrite", 2, 5000, 2, 900);
    let edit = apply_take(&s.doc, &s.take, &plan(RecMode::Replace, RecTarget::Both, 4500, 4500..4500), NONE).unwrap();
    assert_eq!(edit.state.len_frames(), 5000, "the file never grows when recording over");
    let out = content(&edit.state);
    for (c, o) in out.iter().enumerate() {
        assert_eq!(o[..4500], s.doc_data[c][..4500]);
        assert_eq!(o[4500..], s.take_data[c][..500], "the take is cut where the file ends");
    }
}

#[test]
fn one_channel_leaves_the_other_sample_identical() {
    for (target, rec, other) in [(RecTarget::Left, 0usize, 1usize), (RecTarget::Right, 1, 0)] {
        let s = setup("onech", 2, 5000, 1, 600);
        let p = plan(RecMode::Replace, target, 2000, 2000..2000);
        p.check(&s.doc).unwrap();
        assert_eq!(p.take_channels(&s.doc), 1);
        let edit = apply_take(&s.doc, &s.take, &p, NONE).unwrap();
        assert_eq!(edit.state.len_frames(), 5000);
        let out = content(&edit.state);
        assert_eq!(out[other], s.doc_data[other], "the other channel is untouched");
        assert_eq!(out[rec][..2000], s.doc_data[rec][..2000]);
        assert_eq!(out[rec][2000..2600], s.take_data[0][..]);
        assert_eq!(out[rec][2600..], s.doc_data[rec][2600..]);
        assert!(std::sync::Arc::ptr_eq(edit.state.channel(other).unwrap(), s.doc.channel(other).unwrap()), "shared, not even copied");
    }
}

#[test]
fn punch_in_replaces_only_what_was_recorded_inside_the_selection() {
    // A take longer than the selection is cut at the selection's end.
    let s = setup("punch-long", 2, 6000, 2, 1500);
    let p = plan(RecMode::Punch, RecTarget::Both, 0, 2000..3000);
    assert_eq!(p.limit_frames(), Some(1000));
    let edit = apply_take(&s.doc, &s.take, &p, NONE).unwrap();
    assert_eq!(edit.state.len_frames(), 6000);
    let out = content(&edit.state);
    for (c, o) in out.iter().enumerate() {
        assert_eq!(o[..2000], s.doc_data[c][..2000]);
        assert_eq!(o[2000..3000], s.take_data[c][..1000]);
        assert_eq!(o[3000..], s.doc_data[c][3000..]);
    }
    // A take stopped early replaces only its own length.
    let s = setup("punch-short", 2, 6000, 2, 400);
    let edit = apply_take(&s.doc, &s.take, &plan(RecMode::Punch, RecTarget::Both, 0, 2000..3000), NONE).unwrap();
    let out = content(&edit.state);
    assert_eq!(out[0][2000..2400], s.take_data[0][..]);
    assert_eq!(out[0][2400..], s.doc_data[0][2400..]);
}

#[test]
fn punch_in_on_one_channel() {
    let s = setup("punch-one", 2, 6000, 1, 1000);
    let edit = apply_take(&s.doc, &s.take, &plan(RecMode::Punch, RecTarget::Right, 0, 2000..3000), NONE).unwrap();
    let out = content(&edit.state);
    assert_eq!(out[0], s.doc_data[0]);
    assert_eq!(out[1][2000..3000], s.take_data[0][..]);
    assert_eq!(out[1][..2000], s.doc_data[1][..2000]);
    assert_eq!(out[1][3000..], s.doc_data[1][3000..]);
}
