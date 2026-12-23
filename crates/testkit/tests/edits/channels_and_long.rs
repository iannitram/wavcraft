//! Single-channel delete/cut tests on `lr-different` and the 3-hour 200-random-edits undo test.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades};
use wavcraft_core::doc::history::{History, OPEN};
use wavcraft_testkit::{DEFAULT_SEED, LONG, LR, RandomEdit, Rng, content_hash, random_edit};

use super::{NONE, content, kit, load, sessions};

/// Test 9b: Delete with only the left channel active on `lr-different`, crossfades 0: the length
/// stays, the left range is zeros, the right channel is bit-identical, History says "Delete
/// Audio", and undo is bit-identical to before.
#[test]
fn one_channel_delete_silences_that_channel() {
    let doc = load(&kit().join(LR));
    let before = content(&doc);
    let r = 48_000..96_000u64;
    let mut h = History::new(doc.clone(), u64::MAX);
    let ed = edit::delete(&doc, r.clone(), ChannelMask::only(0), NONE).unwrap();
    assert_eq!(ed.label, "Delete Audio");
    h.push_edit(ed);
    assert_eq!(h.undo_label(), Some("Delete Audio"));
    let after = h.current().clone();
    assert_eq!(after.len_frames(), doc.len_frames());
    let got = content(&after);
    assert!(got[0][r.start as usize..r.end as usize].iter().all(|x| *x == 0));
    assert_eq!(got[0][..r.start as usize], before[0][..r.start as usize]);
    assert_eq!(got[0][r.end as usize..], before[0][r.end as usize..]);
    assert_eq!(got[1], before[1]);
    assert!(Arc::ptr_eq(&after.channels()[1], &doc.channels()[1]), "the right channel is shared");
    h.undo().unwrap();
    assert_eq!(h.steps()[0].label(), OPEN);
    assert_eq!(content(h.current()), before);
}

/// Test 9c: Cut with only the left channel active: the clip holds only the left range, and the
/// document is as in 9b.
#[test]
fn one_channel_cut_copies_that_channel_and_silences_it() {
    let doc = load(&kit().join(LR));
    let before = content(&doc);
    let r = 48_000..96_000u64;
    let (ed, clip) = edit::cut(&doc, r.clone(), ChannelMask::only(0), NONE).unwrap();
    assert_eq!(clip.channel_count(), 1);
    let mut c = vec![f32::NAN; clip.len_frames() as usize];
    clip.read(0, 0, &mut c).unwrap();
    assert_eq!(c.iter().map(|x| x.to_bits()).collect::<Vec<_>>(), before[0][r.start as usize..r.end as usize]);
    let as_9b = edit::delete(&doc, r, ChannelMask::only(0), NONE).unwrap();
    assert_eq!(content(&ed.state), content(&as_9b.state));
    assert_eq!(ed.state.len_frames(), doc.len_frames());
}

/// Where the 3-hour kit file is: `WAVCRAFT_KIT` or the Windows dev machine's kit folder.
fn long_file() -> PathBuf {
    std::env::var_os("WAVCRAFT_KIT").map_or_else(|| PathBuf::from("B:/dev/craft/wavcraft-testkit-out"), PathBuf::from).join(LONG)
}

/// Test 10, the long test: on the 3-hour file, 200 random edits (default crossfades), then undo
/// all: bit-identical to the opened file. Prints the times.
#[test]
#[ignore = "needs the 3-hour kit file; run explicitly in release through the build gate"]
fn long_file_200_random_edits_then_undo_all() {
    let path = long_file();
    let total = Instant::now();
    let t = Instant::now();
    let doc = load(&path);
    println!("open: {:.2} s, {} frames", t.elapsed().as_secs_f64(), doc.len_frames());
    let t = Instant::now();
    let want = content_hash(&doc).unwrap();
    println!("hash of the opened document: {:.2} s", t.elapsed().as_secs_f64());
    let mut h = History::new(doc, History::default_cap(&sessions()));
    let mut rng = Rng::new(DEFAULT_SEED, "task-04-long");
    let mut clipboard = None;
    let mut edits: Vec<RandomEdit> = Vec::new();
    for _ in 0..200 {
        edits.push(random_edit(&mut h, &mut rng, Crossfades::default(), 60 * 48_000, &mut clipboard).unwrap());
    }
    report(&edits);
    println!("steps kept: {}, dropped by the cap: {}, history holds {} beyond the current state", h.steps().len(), h.dropped_total(), h.held_bytes());
    let t = Instant::now();
    let mut undos = Vec::new();
    loop {
        let u = Instant::now();
        if h.undo().is_none() {
            break;
        }
        undos.push(u.elapsed());
    }
    undos.sort();
    println!("undo all ({}): {:.3} ms total, slowest {:?}", undos.len(), t.elapsed().as_secs_f64() * 1e3, undos.last());
    assert_eq!(h.dropped_total(), 0, "the cap dropped steps, so undo can't reach the opened file");
    let t = Instant::now();
    assert_eq!(content_hash(h.current()).unwrap(), want, "undo all is not bit-identical to the opened file");
    println!("hash after undo all: {:.2} s", t.elapsed().as_secs_f64());
    println!("test 10 total: {:.1} s", total.elapsed().as_secs_f64());
}

/// Prints per-operation median/slowest edit timings and history push timings.
fn report(edits: &[RandomEdit]) {
    let mut by: std::collections::BTreeMap<&str, Vec<Duration>> = std::collections::BTreeMap::new();
    for e in edits {
        by.entry(e.label.as_str()).or_default().push(e.edit);
    }
    for (label, mut times) in by {
        times.sort();
        println!("  {label:>14}: {:3} edits, median {:?}, slowest {:?}", times.len(), times[times.len() / 2], times.last().unwrap());
    }
    let mut push: Vec<Duration> = edits.iter().map(|e| e.push).collect();
    push.sort();
    println!(
        "  push: median {:?}, slowest {:?}; with 199 steps behind: {:?}",
        push[push.len() / 2],
        push.last().unwrap(),
        edits.last().unwrap().push
    );
}
