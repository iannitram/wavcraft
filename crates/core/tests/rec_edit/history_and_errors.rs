//! History, crossfade, validation, and empty-take tests for recording edits.

use super::{NONE, RATE, RecMode, RecPlan, RecTarget, TempDir, content, doc_in, music, plan, setup, take_data};
use wavcraft_core::EditError;
use wavcraft_core::doc::DocState;
use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::rec_edit::apply_take;

#[test]
fn a_recording_is_one_history_step_and_undo_restores_every_sample() {
    let s = setup("history", 2, 5000, 2, 800);
    let before = content(&s.doc);
    let mut h = History::new(s.doc.clone(), u64::MAX);
    for p in [
        plan(RecMode::Insert, RecTarget::Both, 700, 0..0),
        plan(RecMode::Replace, RecTarget::Left, 100, 100..300),
        plan(RecMode::Punch, RecTarget::Both, 0, 1000..1500),
    ] {
        let steps = h.steps().len();
        let edit = apply_take(h.current(), &s.take, &p, Crossfades::default()).unwrap();
        h.push_edit(edit);
        assert_eq!(h.steps().len(), steps + 1, "{:?}: one step", p.mode);
    }
    assert!(h.steps().iter().skip(1).map(|st| st.label()).eq(["Record", "Record Over", "Punch In"]));
    while h.can_undo() {
        h.undo();
    }
    assert_eq!(content(h.current()), before);
}

#[test]
fn the_default_crossfades_leave_audio_away_from_the_edges_identical() {
    let s = setup("xf", 2, 20_000, 2, 3000);
    let p = plan(RecMode::Insert, RecTarget::Both, 8000, 0..0);
    let edit = apply_take(&s.doc, &s.take, &p, Crossfades::default()).unwrap();
    let out = content(&edit.state);
    let margin = 480; // 10 ms, twice the 5 ms edge fade
    for (c, o) in out.iter().enumerate() {
        assert_eq!(o[..8000 - margin], s.doc_data[c][..8000 - margin]);
        assert_eq!(o[8000 + 3000 + margin..], s.doc_data[c][8000 + margin..]);
        assert_eq!(o[8000 + margin..8000 + 3000 - margin], s.take_data[c][margin..3000 - margin]);
    }
}

#[test]
fn a_take_at_another_rate_is_refused_and_the_document_is_unchanged() {
    let (a, b) = (TempDir::new("rate-doc"), TempDir::new("rate-take"));
    let doc = doc_in(&a.0, RATE, &music(1, 2000));
    let take = doc_in(&b.0, 44_100, &take_data(1, 300));
    let err = apply_take(&doc, &take, &plan(RecMode::Insert, RecTarget::Both, 0, 0..0), NONE).unwrap_err();
    assert!(matches!(err, EditError::SampleRate { .. }), "{err}");
}

#[test]
fn plans_that_cannot_work_are_refused_before_recording() {
    let a = TempDir::new("check");
    let stereo = doc_in(&a.0, RATE, &music(2, 1000));
    let msg = |p: RecPlan, d: &DocState| p.check(d).unwrap_err();
    assert!(msg(plan(RecMode::Insert, RecTarget::Left, 0, 0..0), &stereo).contains("both channels"), "insert can't change one channel's length");
    assert!(msg(plan(RecMode::Punch, RecTarget::Both, 0, 5..5), &stereo).contains("selection"));
    assert!(plan(RecMode::Replace, RecTarget::Right, 10, 10..10).check(&stereo).is_ok());
    let b = TempDir::new("check-mono");
    let mono = doc_in(&b.0, RATE, &music(1, 1000));
    assert!(msg(plan(RecMode::Replace, RecTarget::Right, 0, 0..0), &mono).contains("no right channel"));
    assert!(plan(RecMode::Insert, RecTarget::Left, 0, 0..0).check(&mono).is_ok(), "the only channel is the whole file");
    assert_eq!(plan(RecMode::Insert, RecTarget::Both, 0, 0..0).take_channels(&mono), 1);
    assert_eq!(plan(RecMode::Insert, RecTarget::Both, 0, 0..0).take_channels(&stereo), 2);
    let c = TempDir::new("check-six");
    let six = doc_in(&c.0, RATE, &music(6, 1000));
    assert!(msg(plan(RecMode::Replace, RecTarget::Both, 0, 0..0), &six).contains("mono or stereo"));
    assert!(plan(RecMode::Replace, RecTarget::Left, 0, 0..0).check(&six).is_ok());
}

#[test]
fn an_empty_take_changes_nothing() {
    let (a, b) = (TempDir::new("empty-doc"), TempDir::new("empty-take"));
    let doc = doc_in(&a.0, RATE, &music(2, 1000));
    let take = doc_in(&b.0, RATE, &take_data(2, 0));
    let edit = apply_take(&doc, &take, &plan(RecMode::Insert, RecTarget::Both, 10, 0..0), NONE).unwrap();
    assert!(edit.is_noop());
    let _ = ChannelMask::ALL;
}
