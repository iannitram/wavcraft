//! Card N4.3 (v1 step N4.3): `History::squash_since`, which replaces the steps after a cursor with
//! one step holding the current state, so a run of edits undoes in one step. Locked tests: every
//! expected value is written out here.
//!
//! The four states share a store: block A holds 4 frames (16 bytes on disk), B 2 frames (8 bytes),
//! C 3 frames (12 bytes), D 3 frames (12 bytes). "Open" is A, then E1 is B, E2 is C, E3 is D.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;

use wavcraft_core::doc::edit::{self, Change, ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{Store, StoreOptions};
use wavcraft_core::transcript::{Transcript, Word};

const RATE: u32 = 48_000;

/// A folder in the system's temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-squash-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn mono(store: &Store, piece: Piece) -> DocState {
    DocState::new(store.clone(), vec![Channel::from_pieces([piece])], RATE, SourceFormat::synthetic(RATE, 1)).unwrap()
}

fn content(doc: &DocState) -> Vec<f32> {
    let mut v = vec![0.0f32; doc.len_frames() as usize];
    assert_eq!(doc.read(0, 0, &mut v).unwrap(), v.len());
    v
}

/// A history of four steps: "Open" (A), then E1 (B), E2 (C), E3 (D), cursor on E3.
fn four_steps(dir: &std::path::Path) -> (Store, History) {
    let store = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let a = store.append(&[1.0, 2.0, 3.0, 4.0]).unwrap();
    let b = store.append(&[5.0, 6.0]).unwrap();
    let c = store.append(&[7.0, 8.0, 9.0]).unwrap();
    let d = store.append(&[9.0, 9.0, 9.0]).unwrap();
    let mut h = History::new(mono(&store, Piece::whole(a).unwrap()), u64::MAX);
    h.push("E1", mono(&store, Piece::whole(b).unwrap()));
    h.push("E2", mono(&store, Piece::whole(c).unwrap()));
    h.push("E3", mono(&store, Piece::whole(d).unwrap()));
    (store, h)
}

fn labels(h: &History) -> Vec<String> {
    h.steps().iter().map(|s| s.label().to_string()).collect()
}

#[test]
fn squash_makes_one_step() {
    let t = TempDir::new("one");
    let (_store, mut h) = four_steps(&t.0);
    assert_eq!(h.steps().len(), 4);
    assert_eq!(h.held_bytes(), 36);
    let before = h.held_bytes();

    assert_eq!(h.squash_since(0, "Run Script"), Some(3));
    assert_eq!(h.steps().len(), 2);
    assert_eq!(h.cursor(), 1);
    assert_eq!(h.undo_label(), Some("Run Script"));
    assert!(h.held_bytes() <= before);
    assert_eq!(h.held_bytes(), 16);
    assert_eq!(content(h.current()), [9.0, 9.0, 9.0]);

    let undone = h.undo().unwrap();
    assert_eq!(content(&undone), [1.0, 2.0, 3.0, 4.0]);
    let redone = h.redo().unwrap();
    assert_eq!(content(&redone), [9.0, 9.0, 9.0]);
    assert!(h.redo().is_none());
}

#[test]
fn squash_keeps_the_steps_up_to_cursor() {
    let t = TempDir::new("keeps");
    let (_store, mut h) = four_steps(&t.0);

    assert_eq!(h.squash_since(1, "Run Script"), Some(2));
    assert_eq!(labels(&h), ["Open", "E1", "Run Script"]);
    assert_eq!(h.cursor(), 2);
    let undone = h.undo().unwrap();
    assert_eq!(content(&undone), [5.0, 6.0]);
}

#[test]
fn squash_with_nothing_after_cursor_is_none() {
    let t = TempDir::new("none");
    let (_store, mut h) = four_steps(&t.0);

    assert!(h.squash_since(3, "x").is_none());
    assert_eq!(h.steps().len(), 4);
    assert!(h.squash_since(9, "x").is_none());
    assert_eq!(h.steps().len(), 4);

    h.undo().unwrap();
    assert_eq!(h.cursor(), 2);
    assert!(h.squash_since(2, "x").is_none());
    assert_eq!(h.steps().len(), 4);
}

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
