//! Tests for union change tracking on squash and rollback behaviour with anchors and redo steps.

use super::*;

#[test]
fn squash_records_union_change_for_same_length_and_mixed_steps() {
    let t = TempDir::new("union-change");
    let store = Store::create_with(&t.0, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let samples: Vec<f32> = (0..1000).map(|i| i as f32 / 1000.0).collect();
    let block = store.append(&samples).unwrap();
    let doc =
        DocState::new(store.clone(), vec![Channel::from_pieces([Piece::whole(block).unwrap()])], RATE, SourceFormat::synthetic(RATE, 1)).unwrap();

    // Two same-length edits -> Change::SameLength over their union range.
    let mut h = History::new(doc.clone(), u64::MAX);
    let anchor = h.anchor();
    let e1 = edit::silence(h.current(), 100..250, ChannelMask::only(0), Crossfades::NONE).unwrap();
    h.push_edit(e1);
    let e2 = edit::silence(h.current(), 500..700, ChannelMask::only(0), Crossfades::NONE).unwrap();
    h.push_edit(e2);
    assert_eq!(h.squash_since_anchor(&anchor, "Run Script"), Some(2));
    assert_eq!(h.steps().last().unwrap().change(), &Change::SameLength { range: 100..700, channels: ChannelMask::only(0) });

    // Same-length followed by a length-changing edit -> LengthFrom at the earliest affected frame.
    let mut h2 = History::new(doc, u64::MAX);
    let anchor2 = h2.anchor();
    let s1 = edit::silence(h2.current(), 200..300, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h2.push_edit(s1);
    let d = edit::delete(h2.current(), 600..700, ChannelMask::ALL, Crossfades::NONE).unwrap();
    h2.push_edit(d);
    assert_eq!(h2.squash_since_anchor(&anchor2, "Run Script"), Some(2));
    assert_eq!(h2.steps().last().unwrap().change(), &Change::LengthFrom { frame: 200 });
}

#[test]
fn rollback_by_step_id_restores_evicted_anchor_state_and_transcript() {
    let t = TempDir::new("evict-rollback");
    let store = Store::create_with(&t.0, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let a = store.append(&[1.0, 2.0, 3.0, 4.0]).unwrap();
    let b = store.append(&[5.0, 6.0, 7.0, 8.0]).unwrap();
    let c = store.append(&[9.0, 10.0]).unwrap();
    let d = store.append(&[11.0, 12.0]).unwrap();

    let transcript = Arc::new(Transcript::new(RATE, vec![Word { text: "hello".into(), start: 0, end: 4 }]));
    let initial = mono(&store, Piece::whole(a).unwrap()).with_transcript(Some(transcript.clone()));
    let mut h = History::new(initial, u64::MAX);
    h.push("E1", mono(&store, Piece::whole(b).unwrap()).with_transcript(Some(transcript.clone())));
    let anchor = h.anchor();
    let pre_id = anchor.id();

    // Tiny cap forces E1 (the anchor) and Open to be evicted as new steps arrive.
    h.set_cap_disk_bytes(1);
    h.push("S1", mono(&store, Piece::whole(c).unwrap()));
    h.push("S2", mono(&store, Piece::whole(d).unwrap()));
    assert!(h.index_of(pre_id).is_none(), "anchor step should have been evicted by tiny cap");

    h.rollback_to(&anchor);
    assert_eq!(h.steps().len(), 1);
    assert_eq!(h.cursor(), 0);
    assert_eq!(h.current_id(), pre_id);
    assert_eq!(content(h.current()), [5.0, 6.0, 7.0, 8.0]);
    assert_eq!(h.current().transcript(), Some(&transcript));
    assert_eq!(h.held_bytes(), 0);
}

#[test]
fn rollback_preserves_pre_script_redo_steps_when_nothing_was_pushed() {
    let t = TempDir::new("preserve-redo");
    let (_store, mut h) = four_steps(&t.0);
    h.undo().unwrap();
    let anchor = h.anchor();
    assert_eq!(h.cursor(), 2);
    assert_eq!(h.redo_label(), Some("E3"));

    h.rollback_to(&anchor);
    assert_eq!(h.cursor(), 2);
    assert_eq!(h.steps().len(), 4);
    assert_eq!(h.redo_label(), Some("E3"));
}
