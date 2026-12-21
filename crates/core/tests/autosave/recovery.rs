//! Crash recovery round-trips for documents, history steps, pack appending, and zero blocks.

use std::path::PathBuf;

use wavcraft_core::History;
use wavcraft_core::autosave::{Snapshot, recover, recoverable_sessions, write_journal};
use wavcraft_core::doc::edit::{self, ChannelMask};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{Store, StoreOptions};

use super::{NONE, RATE, TempDir, all_files, content, crashed, opts};

#[test]
fn a_crashed_session_comes_back_with_its_document_and_history() {
    let t = TempDir::new("roundtrip");
    let (dir, seen, cursor) = crashed(&t.0, 100_000, 200_000, 7_000);
    let found = recoverable_sessions(&t.0);
    assert_eq!(found.len(), 1, "{found:?}");
    let info = found[0].info.as_ref().unwrap();
    assert_eq!((info.labels.len(), info.cursor, info.channels, info.sample_rate), (seen.len(), cursor, 2, RATE));
    assert_eq!(info.labels, seen.iter().map(|s| s.0.clone()).collect::<Vec<_>>());

    let rec = recover(&dir, opts(200_000)).unwrap();
    assert_eq!(rec.cursor, cursor);
    assert_eq!(rec.steps.len(), seen.len());
    for ((label, state), (want_label, want)) in rec.steps.iter().zip(&seen) {
        assert_eq!(label, want_label);
        assert_eq!(&content(state), want, "step {label}");
    }
    let src = rec.steps[0].1.source();
    assert_eq!(src.path, PathBuf::from("/some where/my file %1.wav"));
    assert_eq!(src.warnings, vec!["cut short: 12 frames missing".to_string()]);

    // The history works: undo, redo, and a new edit leave every step intact.
    let mut h = rec.into_history(u64::MAX).unwrap();
    assert_eq!(h.undo_label(), Some(seen[cursor].0.as_str()));
    assert!(h.redo().is_some());
    assert!(h.redo().is_none(), "the cursor was on the one before the last step");
    assert_eq!(h.redo_label(), None);
    let cur = h.current().clone();
    let more = edit::delete(&cur, 0..100, ChannelMask::ALL, NONE).unwrap();
    h.push_edit(more);
    let after = content(h.current());
    assert_eq!(after[0].len() as u64, h.current().len_frames());
    h.go_to(0).unwrap();
    assert_eq!(content(h.current()), seen[0].1);
}

#[test]
fn a_recovered_store_writes_to_a_new_pack_and_cleans_up_when_closed() {
    let t = TempDir::new("append");
    let (dir, seen, _) = crashed(&t.0, 30_000, 1 << 20, 5_000);
    let before = all_files(&dir).into_iter().filter(|(n, _)| n.starts_with("pack-")).collect::<Vec<_>>();
    let rec = recover(&dir, StoreOptions { keep: false, ..opts(1 << 20) }).unwrap();
    let h = rec.into_history(u64::MAX).unwrap();
    let block = h.current().store().append(&[0.5; 100]).unwrap();
    assert!(block.block().pack > before.len() as u32, "new blocks go after the packs found: pack {}", block.block().pack);
    // The old packs are byte for byte what they were.
    for (name, bytes) in &before {
        assert_eq!(&std::fs::read(dir.join(name)).unwrap(), bytes, "{name}");
    }
    assert_eq!(content(h.steps()[0].state()), seen[0].1);
    drop(block);
    drop(h);
    assert!(!dir.exists(), "a clean close removes the recovered session folder");
}

#[test]
fn a_zero_block_and_a_one_channel_document_round_trip() {
    let t = TempDir::new("zero");
    let s = Store::create_session(Some(&t.0), opts(1 << 20)).unwrap();
    let mono = Channel::from_pieces([Piece::whole(s.append(&[0.25; 300]).unwrap()).unwrap(), Piece::zeros(1_000).unwrap()]);
    let d = DocState::new(s.clone(), vec![mono], 44_100, SourceFormat::synthetic(44_100, 1)).unwrap();
    let h = History::new(d, u64::MAX);
    write_journal(&s, &Snapshot::of(&h)).unwrap();
    let want = content(h.current());
    let dir = s.dir().to_path_buf();
    drop(h);
    drop(s);
    let rec = recover(&dir, opts(1 << 20)).unwrap();
    assert_eq!(content(&rec.steps[0].1), want);
    assert_eq!(rec.steps[0].1.sample_rate(), 44_100);
}
