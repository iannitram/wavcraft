//! History redo truncation after push and disk-cap eviction of oldest steps and packs.

use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::edit::{self, ChannelMask};
use wavcraft_core::doc::history::History;
use wavcraft_core::store::BLOCK_FRAMES;

use super::{NONE, TempDir, bits, content, data, doc_from, doc_with, store};

/// Test 5: a push after an undo drops the redo steps.
#[test]
fn push_after_undo_drops_redo_steps() {
    let dir = TempDir::new("t5");
    let s = store(&dir.0.join("s"), 1 << 20);
    let doc = doc_from(&s, &data(1, 10_000, 1), 1_000);
    let mut h = History::new(doc, u64::MAX);
    for i in 0..4u64 {
        let ed = edit::delete(h.current(), i * 10..i * 10 + 5, ChannelMask::ALL, NONE).unwrap();
        h.push_edit(ed);
    }
    assert_eq!(h.steps().len(), 5);
    h.undo().unwrap();
    h.undo().unwrap();
    assert!(h.can_redo());
    assert_eq!(h.redo_label(), Some(edit::DELETE));
    let ed = edit::silence(h.current(), 0..100, ChannelMask::ALL, NONE).unwrap();
    h.push_edit(ed);
    assert!(!h.can_redo());
    assert_eq!(h.steps().len(), 4);
    assert_eq!(h.undo_label(), Some(edit::SILENCE));
    assert_eq!(h.steps().iter().map(|s| s.label()).collect::<Vec<_>>(), ["Open", "Delete", "Delete", "Silence"]);
}

/// Test 6: cap 10 MiB, 20 `replace_range` steps of 1 MiB of new audio each, packs of 1 MiB.
#[test]
fn disk_cap_drops_the_oldest_steps_and_their_packs() {
    let dir = TempDir::new("t6");
    let mib = 1u64 << 20;
    let s = store(&dir.0.join("s"), mib);
    let frames = (mib / 4) as usize; // 1 MiB of f32, mono
    // The start is f32 too here, so each state is 1 MiB and fills one pack.
    let doc = doc_with(&s, &data(1, frames, 6), BLOCK_FRAMES, false);
    let mut h = History::new(doc, 10 * mib);
    let mut dropped = 0;
    for k in 0..20 {
        let ed = edit::replace_range(h.current(), 0..frames as u64, ChannelMask::ALL, "Gain", NONE, &AtomicBool::new(false), |_, i, o| {
            for (a, b) in i[0].iter().zip(o[0].iter_mut()) {
                *b = *a + 1.0;
            }
            Ok(())
        })
        .unwrap();
        let d = h.push_edit(ed);
        // Each state holds 1 MiB of its own; 10 MiB beyond the current one fit, so 11 steps stay.
        let expect = usize::from(k + 2 > 11);
        assert_eq!(d, expect, "push {k}");
        dropped += d;
        assert!(h.held_bytes() <= 10 * mib, "push {k}: {} held", h.held_bytes());
    }
    assert_eq!(dropped, 10);
    assert_eq!(h.dropped_total(), 10);
    assert_eq!(h.steps().len(), 11);
    assert_eq!(h.held_bytes(), 10 * mib);
    // The packs of dropped steps are gone: 11 states of 1 MiB live, each in its own pack.
    assert_eq!(s.bytes_live(), 11 * mib);
    assert_eq!(s.packs().len(), 11, "one pack per kept state (the last one still being written)");
    assert_eq!(s.bytes_on_disk(), 11 * mib);
    // Undo works back to the oldest step kept (the 10th edit: every sample + 10).
    while h.undo().is_some() {}
    assert_eq!(h.cursor(), 0);
    let first = content(h.current());
    let want: Vec<f32> = data(1, frames, 6)[0].iter().map(|x| (1..=10).fold(*x, |v, _| v + 1.0)).collect();
    assert_eq!(bits(&first), bits(&[want]));
}
