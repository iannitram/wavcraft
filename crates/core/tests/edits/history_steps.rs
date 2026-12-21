//! History navigation (`go_to`, `clear`, `delete_step`), byte accounting, and free-space checks.

use wavcraft_core::doc::edit::{self, Change, ChannelMask, PasteAt};
use wavcraft_core::doc::history::{History, NoSpace};

use super::{NONE, TempDir, data, doc_from, replace, store};

/// Clear History, go_to, labels, made bytes, and the space check.
#[test]
fn history_clear_go_to_labels_and_space() {
    let dir = TempDir::new("hist");
    let s = store(&dir.0.join("s"), 1 << 20);
    let doc = doc_from(&s, &data(2, 10_000, 12), 2_000);
    let mut h = History::new(doc.clone(), u64::MAX);
    assert_eq!(h.steps()[0].made_bytes(), 2 * 10_000 * 2, "16-bit blocks: 2 bytes a sample");
    assert_eq!(h.undo_label(), None);
    let (ed, clip) = edit::cut(&doc, 100..200, ChannelMask::ALL, NONE).unwrap();
    h.push_edit(ed);
    assert_eq!(h.undo_label(), Some("Cut"));
    let ed = edit::paste(h.current(), PasteAt::Insert(0), &clip, ChannelMask::ALL, NONE).unwrap();
    h.push_edit(ed);
    assert_eq!(h.steps()[2].made_bytes(), 0, "a paste shares blocks");
    let ed = replace(h.current(), 0..1_000, ChannelMask::only(1), NONE);
    assert_eq!(ed.change, Change::SameLength { range: 0..1_000, channels: ChannelMask::only(1) });
    h.push_edit(ed);
    assert_eq!(h.steps()[3].made_bytes(), 1_000 * 4);
    assert_eq!(h.held_bytes(), 0, "the replaced blocks are still used by the current state");
    h.go_to(1).unwrap();
    assert_eq!(h.undo_label(), Some("Cut"));
    assert_eq!(h.redo_label(), Some("Paste"));
    assert!(h.go_to(9).is_none());
    h.undo().unwrap();
    assert!(std::sync::Arc::ptr_eq(&h.current().channels()[0], &doc.channels()[0]));
    h.redo().unwrap();
    let cur = h.current().clone();
    h.clear();
    assert_eq!(h.steps().len(), 1);
    assert!(std::sync::Arc::ptr_eq(h.current(), &cur));
    assert!(!h.can_undo() && !h.can_redo());
    assert_eq!(h.held_bytes(), 0);
    // Space: 5 GB free; a job may use all but 2 GB of it.
    let h = h.with_free_space(|_| Some(5_000_000_000));
    assert!(h.can_afford(3_000_000_000).is_ok());
    let e = h.can_afford(3_000_000_001).unwrap_err();
    assert_eq!(e, NoSpace { needed: 3_000_000_001, free: 5_000_000_000 });
    assert!(e.to_string().starts_with("needs 3.0 GB, 5.0 GB free"));
    let h = h.with_free_space(|_| None);
    assert!(h.can_afford(u64::MAX).is_ok());
}

/// Deleting a history state removes it and every later state; Open can't go (f15).
#[test]
fn history_delete_step_drops_it_and_later_steps() {
    let dir = TempDir::new("hdel");
    let s = store(&dir.0.join("s"), 1 << 20);
    let doc = doc_from(&s, &data(2, 10_000, 5), 2_000);
    let mut h = History::new(doc.clone(), u64::MAX);
    let mut states = vec![h.current().clone()];
    for r in [100..200u64, 300..400, 500..600, 700..800] {
        let ed = edit::delete(h.current(), r, ChannelMask::ALL, NONE).unwrap();
        h.push_edit(ed);
        states.push(h.current().clone());
    }
    assert_eq!(h.steps().len(), 5);
    assert_eq!(h.delete_step(0), None, "Open stays");
    assert_eq!(h.delete_step(9), None, "no such step");
    // The cursor is on step 4. Delete step 3: steps 3 and 4 go; the cursor moves to 2.
    let removed = h.delete_step(3).unwrap();
    assert_eq!(removed, 2);
    assert_eq!(h.steps().len(), 3);
    assert_eq!(h.cursor(), 2);
    assert!(std::sync::Arc::ptr_eq(h.current(), &states[2]));
    assert!(!h.can_redo());
    // With the cursor before the deleted step, the cursor stays.
    h.go_to(1).unwrap();
    assert_eq!(h.delete_step(2), Some(1));
    assert_eq!(h.cursor(), 1);
    assert!(std::sync::Arc::ptr_eq(h.current(), &states[1]));
    // Block counts follow: only the blocks of Open and step 1 are held.
    let mut want = History::new(doc.clone(), u64::MAX);
    want.push_edit(edit::delete(want.current(), 100..200, ChannelMask::ALL, NONE).unwrap());
    assert_eq!(h.held_bytes(), want.held_bytes());
    assert_eq!(h.held_blocks().len(), want.held_blocks().len());
    // Deleting the cursor's own step falls back to the one before.
    assert_eq!(h.delete_step(1), Some(1));
    assert_eq!(h.cursor(), 0);
    assert!(std::sync::Arc::ptr_eq(h.current(), &states[0]));
    assert_eq!(h.held_bytes(), 0);
}
