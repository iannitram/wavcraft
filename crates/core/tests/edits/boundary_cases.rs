//! Empty-range crop/delete/cut regression (W1), zero-write silence, and file-end fade shortening.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashSet;

use wavcraft_core::doc::DocState;
use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades, PasteAt};
use wavcraft_core::doc::history::History;
use wavcraft_core::store::BlockId;

use super::random_model::{Op, apply};
use super::{Model, NONE, TempDir, check, content, data, doc_from, sine, store};

/// Where `after` holds blocks `before` doesn't (merged where they touch), as (start, frames).
pub(crate) fn fade_spans(before: &DocState, after: &DocState) -> Vec<(u64, u64)> {
    let old: HashSet<BlockId> = before.channels().iter().flat_map(|c| c.pieces().iter().map(|p| p.block().id())).collect();
    let ch = after.channel(0).unwrap();
    let mut spans: Vec<(u64, u64)> = Vec::new();
    for (i, p) in ch.pieces().iter().enumerate() {
        if p.block().is_zero() || old.contains(&p.block().id()) {
            continue;
        }
        let start = ch.piece_start(i).unwrap();
        match spans.last_mut() {
            Some(last) if last.0 + last.1 == start => last.1 += u64::from(p.len()),
            _ => spans.push((start, u64::from(p.len()))),
        }
    }
    spans
}

/// W1 (the Linux handheld's verification, 2026-10-15): a Crop of an empty range, at the end of the file
/// (`s == len`, what the property test kept drawing) and in the middle (`s == e`), leaves a
/// non-empty document unchanged and adds no history step, in the edit and in the model; so do
/// Delete and Cut of an empty range. Fixed inputs, no random draw (`plan/tasks/audition-check.md`,
/// 2026-10-16 Result, item 6).
#[test]
fn crop_of_an_empty_range_changes_nothing() {
    let dir = TempDir::new("w1");
    let s = store(&dir.0.join("s"), 1 << 20);
    let frames = 10_000usize;
    let start = data(2, frames, 21);
    let doc = doc_from(&s, &start, 3_000);
    let len = frames as u64;
    for r in [len..len, 4_321..4_321, 0..0] {
        let ru = r.start as usize..r.end as usize;
        let mut h = History::new(doc.clone(), u64::MAX);
        let mut m = Model(start.clone());
        m.crop(ru.clone(), ChannelMask::ALL);
        assert_eq!(m, Model(start.clone()), "model crop {r:?}");
        m.delete(ru.clone(), ChannelMask::ALL);
        assert_eq!(m, Model(start.clone()), "model delete {r:?}");
        let eds = [
            edit::crop(&doc, r.clone(), ChannelMask::ALL, NONE).unwrap(),
            edit::delete(&doc, r.clone(), ChannelMask::ALL, NONE).unwrap(),
            edit::delete(&doc, r.clone(), ChannelMask::only(0), NONE).unwrap(),
            edit::cut(&doc, r.clone(), ChannelMask::ALL, NONE).unwrap().0,
            edit::cut(&doc, r.clone(), ChannelMask::only(1), NONE).unwrap().0,
        ];
        for ed in eds {
            assert!(ed.is_noop(), "{} {r:?}", ed.label);
            assert_eq!(ed.state.len_frames(), len);
            assert!(ed.state.channels().iter().zip(doc.channels()).all(|(a, b)| std::sync::Arc::ptr_eq(a, b)));
            check(&ed.state, &m, &format!("{} {r:?}", ed.label));
            assert_eq!(h.push_edit(ed), 0);
        }
        assert_eq!(h.steps().len(), 1, "no history step for {r:?}");
    }
    // The property test's own path, with the draw that failed on main: kind 6 (Crop), `a == len`
    // so `s == len`, both channels.
    let mut h = History::new(doc.clone(), u64::MAX);
    let mut model = Model(start.clone());
    let mut clipboard = None;
    apply(&Op { kind: 6, a: frames as u32, b: 0, mask: 3 }, &mut h, &mut model, &mut clipboard);
    check(h.current(), &model, "kind 6 at s == len");
    assert_eq!(model.len(), frames);
    assert_eq!(h.steps().len(), 1);
}

/// Test 7: Silence and Insert Silence write nothing (crossfades 0) and give exact zeros.
#[test]
fn silence_writes_nothing_and_is_exact_zeros() {
    let dir = TempDir::new("t7");
    let s = store(&dir.0.join("s"), 1 << 20);
    let doc = doc_from(&s, &data(2, 50_000, 7), 5_000);
    s.flush().unwrap();
    let before = (s.bytes_on_disk(), s.bytes_live());
    let a = edit::silence(&doc, 1_234..40_000, ChannelMask::ALL, NONE).unwrap().state;
    let b = edit::insert_silence(&a, 10_000, 100_000, NONE).unwrap().state;
    let c = edit::delete(&b, 3..30_000, ChannelMask::only(1), NONE).unwrap().state;
    assert_eq!((s.bytes_on_disk(), s.bytes_live()), before);
    let got = content(&b);
    assert!(got.iter().all(|ch| ch[1_234..10_000].iter().chain(&ch[10_000..140_000]).all(|x| x.to_bits() == 0)));
    assert_eq!(b.len_frames(), 150_000);
    assert!(content(&c)[1][3..30_000].iter().all(|x| x.to_bits() == 0));
}

/// A one-channel Delete at default crossfades fades inside the range and leaves the other
/// channel shared; a fade shortens at the ends of the file.
#[test]
fn fades_shorten_at_the_file_ends() {
    let dir = TempDir::new("ends");
    let s = store(&dir.0.join("s"), 64 << 20);
    let doc = doc_from(&s, &[sine(10_000, 0.0), sine(10_000, 1.0)], 4_000);
    let xf = Crossfades::default();
    // Delete from the very start: there is nothing before to join, so no crossfade.
    let d = edit::delete(&doc, 0..1_000, ChannelMask::ALL, xf).unwrap().state;
    assert!(fade_spans(&doc, &d).is_empty());
    // Delete near the start: only 10 frames before the join.
    let d = edit::delete(&doc, 10..1_000, ChannelMask::ALL, xf).unwrap().state;
    assert_eq!(fade_spans(&doc, &d), vec![(0, 96)]);
    // Paste a short clip: the two fades share it.
    let clip = edit::copy(&doc, 500..600, ChannelMask::ALL).unwrap();
    let p = edit::paste(&doc, PasteAt::Insert(5_000), &clip, ChannelMask::ALL, xf).unwrap().state;
    assert_eq!(fade_spans(&doc, &p), vec![(5_000, 100)]);
    // One-channel delete: the right channel is the same Arc.
    let one = edit::delete(&doc, 2_000..3_000, ChannelMask::only(0), xf).unwrap();
    assert_eq!(one.label, edit::DELETE_AUDIO);
    assert!(std::sync::Arc::ptr_eq(&one.state.channels()[1], &doc.channels()[1]));
    assert_eq!(fade_spans(&doc, &one.state), vec![(2_000, 240), (3_000 - 240, 240)]);
}
