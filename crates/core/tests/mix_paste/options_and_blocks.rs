//! Mix Paste crossfade, channel mask, no-op, multi-block streaming, and undo tests.

use super::*;

#[test]
fn a_crossfade_blends_the_edges_and_leaves_the_middle() {
    let t = TempDir::new("fade");
    let s = store(&t.0);
    let doc = doc_from(&s, &[vec![0.0; 1000]]);
    let src = doc_from(&s, &[vec![1.0; 200]]);
    let clip = edit::copy(&src, 0..200, ChannelMask::ALL).unwrap();
    let mut opts = MixOptions::new(MixMode::Overwrite);
    opts.crossfade = Duration::from_secs_f64(20.0 / f64::from(RATE));
    let got = content(&run(&doc, 400, &clip, &opts).state).remove(0);
    assert_eq!(got.len(), 1000);
    assert!(got[400] < 0.5 && got[400] >= 0.0, "starts mostly old: {}", got[400]);
    assert_eq!(got[400 + 100], 1.0);
    assert!(got[399] == 0.0 && got[600] == 0.0);
    assert!(got[599] > 0.0 && got[599] < 1.0, "the end blends back: {}", got[599]);
}

#[test]
fn one_channel_active_writes_only_that_channel_and_keeps_the_length() {
    let t = TempDir::new("mask");
    let s = store(&t.0);
    let doc = doc_from(&s, &[vec![1.0; 6], vec![2.0; 6]]);
    let src = doc_from(&s, &[vec![5.0; 2], vec![7.0; 2]]);
    let clip = edit::copy(&src, 0..2, ChannelMask::ALL).unwrap();
    let opts = MixOptions::new(MixMode::Insert);
    let e = edit::mix_paste(&doc, 1, &clip, ChannelMask::only(1), &opts, &AtomicBool::new(false)).unwrap();
    let c = content(&e.state);
    assert_eq!(c[0], vec![1.0; 6]);
    assert_eq!(c[1], vec![2.0, 7.0, 7.0, 2.0, 2.0, 2.0]);
}

#[test]
fn an_empty_clip_or_the_end_of_the_file_is_no_edit() {
    let t = TempDir::new("noop");
    let (doc, clip, opts) = setup(&t, MixMode::Overlap);
    assert!(run(&doc, 8, &clip, &opts).is_noop(), "nothing left to mix into");
}

#[test]
fn a_large_mix_is_made_in_blocks() {
    let t = TempDir::new("big");
    let s = store(&t.0);
    let n = BLOCK_FRAMES * 3 + 17;
    let doc = doc_from(&s, &[(0..n).map(|i| (i % 7) as f32).collect()]);
    let src = doc_from(&s, &[(0..1000).map(|i| (i % 5) as f32).collect()]);
    let clip = edit::copy(&src, 0..1000, ChannelMask::ALL).unwrap();
    let mut opts = MixOptions::new(MixMode::Overlap);
    opts.loops = 200; // 200 000 frames: spans several blocks and wraps the clip inside them
    let got = content(&run(&doc, 5, &clip, &opts).state).remove(0);
    assert_eq!(got.len(), n);
    for i in [0usize, 4, 5, 6, 1004, 1005, 65_535, 65_541, 65_542, 150_000, n - 1] {
        let old = (i % 7) as f32;
        let add = if (5..5 + 200_000).contains(&i) { ((i - 5) % 1000 % 5) as f32 } else { 0.0 };
        assert_eq!(got[i], old + add, "frame {i}");
    }
}

#[test]
fn undo_returns_to_the_original() {
    let t = TempDir::new("undo");
    let (doc, clip, opts) = setup(&t, MixMode::Overwrite);
    let before = content(&doc);
    let e = run(&doc, 0, &clip, &opts);
    assert_ne!(content(&e.state), before);
    assert_eq!(content(&doc), before, "the state the edit started from is untouched");
}
