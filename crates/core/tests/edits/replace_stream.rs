//! Streaming `replace_range`, cancellation cleanup, and 16-bit/F32 block encoding preservation.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades, EditError};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Encoding};

use super::{Model, NONE, RATE, TempDir, append16, check, data, doc_from, replace, store};

/// Test 7b: `replace_range` over 10 minutes reuses one set of buffers (two chunks per channel,
/// never more), and a cancel halfway leaves the document unchanged and its new blocks freed.
#[test]
fn replace_range_streams_and_cancels() {
    let dir = TempDir::new("t7b");
    let s = store(&dir.0.join("s"), 64 << 20);
    let one = append16(&s, &data(1, BLOCK_FRAMES, 77)[0], true);
    assert_eq!(one.encoding(), Encoding::I16);
    let frames = 10 * 60 * u64::from(RATE);
    let mut ch = Channel::new();
    while ch.len() < frames {
        ch.push(Piece::new(one.clone(), 0, (frames - ch.len()).min(BLOCK_FRAMES as u64) as u32).unwrap());
    }
    let doc = DocState::new(s.clone(), vec![ch.clone(), ch], RATE, SourceFormat::synthetic(RATE, 2)).unwrap();
    let live = s.bytes_live();
    let mut buffers: HashSet<usize> = HashSet::new();
    let mut calls = 0u64;
    let mut longest = 0usize;
    let ed = edit::replace_range(&doc, 0..frames, ChannelMask::ALL, "Gain", NONE, &AtomicBool::new(false), |_, i, o| {
        calls += 1;
        for b in i {
            buffers.insert(b.as_ptr() as usize);
            longest = longest.max(b.len());
        }
        for b in o.iter_mut() {
            buffers.insert(b.as_ptr() as usize);
        }
        for (a, b) in i.iter().zip(o.iter_mut()) {
            for (x, y) in a.iter().zip(b.iter_mut()) {
                *y = x * 0.5;
            }
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(calls, frames.div_ceil(BLOCK_FRAMES as u64));
    assert_eq!(buffers.len(), 4, "two input and two output buffers, reused for every chunk");
    assert_eq!(longest, BLOCK_FRAMES);
    assert_eq!(s.bytes_live(), live + frames * 2 * 4);
    let mut x = vec![0.0f32; 1_000];
    ed.state.read(1, frames - 1_000, &mut x).unwrap();
    let mut y = vec![0.0f32; 1_000];
    doc.read(1, frames - 1_000, &mut y).unwrap();
    assert!(x.iter().zip(&y).all(|(a, b)| a.to_bits() == (b * 0.5).to_bits()));
    drop(ed);
    assert_eq!(s.bytes_live(), live);

    // Cancel halfway.
    let cancel = AtomicBool::new(false);
    let before = content_hash(&doc);
    let r = edit::replace_range(&doc, 0..frames, ChannelMask::ALL, "Gain", NONE, &cancel, |at, i, o| {
        if at >= frames / 2 {
            cancel.store(true, Ordering::Relaxed);
        }
        for (a, b) in i.iter().zip(o.iter_mut()) {
            b.copy_from_slice(a);
        }
        Ok(())
    });
    assert!(matches!(r, Err(EditError::Cancelled)));
    assert_eq!(s.bytes_live(), live, "the blocks written before the cancel are dead");
    assert_eq!(content_hash(&doc), before);
}

/// Hash every sample bit pattern across all channels of `doc`.
fn content_hash(doc: &DocState) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut buf = vec![0.0f32; BLOCK_FRAMES];
    for c in 0..doc.channel_count() {
        let mut at = 0;
        while at < doc.len_frames() {
            let n = doc.read(c, at, &mut buf).unwrap();
            for x in &buf[..n] {
                x.to_bits().hash(&mut h);
            }
            at += n as u64;
        }
    }
    h.finish()
}

/// Task 04b test 5: on a 16-bit document, a whole-document `replace_range` writes `F32` blocks and
/// leaves the original `I16` blocks as they were (the undo step still reads them bit-exact); a
/// partial one changes only its range, and the blocks outside it stay `I16`.
#[test]
fn effects_on_a_16_bit_document_write_f32_and_leave_the_rest_i16() {
    let dir = TempDir::new("t04b5");
    let s = store(&dir.0.join("s"), 1 << 20);
    let start = data(2, 200_000, 5);
    let doc = doc_from(&s, &start, BLOCK_FRAMES);
    let enc = |d: &DocState| -> Vec<Encoding> {
        let mut v: Vec<Encoding> =
            d.channels().iter().flat_map(|c| c.pieces().iter().filter(|p| !p.block().is_zero()).map(|p| p.block().encoding())).collect();
        v.dedup();
        v
    };
    assert_eq!(enc(&doc), vec![Encoding::I16]);
    assert_eq!(doc.disk_bytes_referenced(), 200_000 * 2 * 2);
    let mut h = History::new(doc, u64::MAX);
    let all = replace(h.current(), 0..200_000, ChannelMask::ALL, Crossfades::default());
    assert_eq!(enc(&all.state), vec![Encoding::F32], "a whole-document effect makes f32 blocks");
    h.push_edit(all);
    h.undo().unwrap();
    assert_eq!(enc(h.current()), vec![Encoding::I16], "the untouched start is still I16");
    check(h.current(), &Model(start.clone()), "undo");
    // A partial effect: only the range (and its crossfades, inside it) is new.
    let part = replace(h.current(), 70_000..80_000, ChannelMask::only(0), NONE);
    let pieces = part.state.channel(0).unwrap().pieces();
    let encs: Vec<Encoding> = pieces.iter().map(|p| p.block().encoding()).collect();
    assert!(encs.contains(&Encoding::F32) && encs.iter().filter(|e| **e == Encoding::I16).count() >= 2, "{encs:?}");
    assert!(part.state.channel(1).unwrap().pieces().iter().all(|p| p.block().encoding() == Encoding::I16));
    let mut m = Model(start);
    m.replace(70_000..80_000, ChannelMask::only(0));
    check(&part.state, &m, "partial effect");
    // The bytes count each block once, at its own width: every I16 block (both sides of the
    // range still use the one it cut) plus the new f32 range.
    assert_eq!(part.state.disk_bytes_referenced(), 200_000 * 2 * 2 + 10_000 * 4);
}
