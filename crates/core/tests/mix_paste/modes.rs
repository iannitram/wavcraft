//! Mix Paste mode, invert, and loop tests on small synthetic clips.

use super::*;

#[test]
fn insert_pushes_the_rest_right() {
    let t = TempDir::new("insert");
    let (doc, clip, opts) = setup(&t, MixMode::Insert);
    let e = run(&doc, 2, &clip, &opts);
    assert_eq!(content(&e.state)[0], vec![1.0, 2.0, 10.0, 20.0, 30.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
    assert_eq!(e.label, "Mix Paste");
    assert_eq!(e.change, Change::LengthFrom { frame: 2 });
}

#[test]
fn overlap_sums_with_per_channel_volumes() {
    let t = TempDir::new("overlap");
    let (doc, clip, mut opts) = setup(&t, MixMode::Overlap);
    let e = run(&doc, 2, &clip, &opts);
    assert_eq!(content(&e.state)[0], vec![1.0, 2.0, 13.0, 24.0, 35.0, 6.0, 7.0, 8.0]);
    assert_eq!(e.change, Change::SameLength { range: 2..5, channels: ChannelMask::only(0) });
    opts.copied_pct = vec![50.0];
    opts.existing_pct = vec![200.0];
    let e = run(&doc, 2, &clip, &opts);
    assert_eq!(content(&e.state)[0], vec![1.0, 2.0, 11.0, 18.0, 25.0, 6.0, 7.0, 8.0]);
}

#[test]
fn overwrite_replaces_for_the_clips_length() {
    let t = TempDir::new("overwrite");
    let (doc, clip, mut opts) = setup(&t, MixMode::Overwrite);
    opts.existing_pct = vec![0.0]; // ignored by Overwrite
    let e = run(&doc, 4, &clip, &opts);
    assert_eq!(content(&e.state)[0], vec![1.0, 2.0, 3.0, 4.0, 10.0, 20.0, 30.0, 8.0]);
}

#[test]
fn overwrite_stops_at_the_end_of_the_file() {
    let t = TempDir::new("overwrite-end");
    let (doc, clip, opts) = setup(&t, MixMode::Overwrite);
    let e = run(&doc, 6, &clip, &opts);
    assert_eq!(content(&e.state)[0], vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 10.0, 20.0]);
}

#[test]
fn modulate_multiplies() {
    let t = TempDir::new("modulate");
    let (doc, clip, mut opts) = setup(&t, MixMode::Modulate);
    let e = run(&doc, 1, &clip, &opts);
    assert_eq!(content(&e.state)[0], vec![1.0, 20.0, 60.0, 120.0, 5.0, 6.0, 7.0, 8.0]);
    opts.copied_pct = vec![10.0];
    let e = run(&doc, 1, &clip, &opts);
    assert_eq!(content(&e.state)[0], vec![1.0, 2.0 * 1.0, 3.0 * 2.0, 4.0 * 3.0, 5.0, 6.0, 7.0, 8.0]);
}

#[test]
fn invert_flips_the_pasted_audio() {
    let t = TempDir::new("invert");
    let (doc, clip, mut opts) = setup(&t, MixMode::Overlap);
    opts.invert = true;
    let e = run(&doc, 0, &clip, &opts);
    assert_eq!(content(&e.state)[0], vec![-9.0, -18.0, -27.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
    let mut ins = MixOptions::new(MixMode::Insert);
    ins.invert = true;
    let e = run(&doc, 8, &clip, &ins);
    assert_eq!(&content(&e.state)[0][8..], &[-10.0, -20.0, -30.0]);
}

#[test]
fn loops_repeat_the_clip() {
    let t = TempDir::new("loops");
    let (doc, clip, mut opts) = setup(&t, MixMode::Insert);
    opts.loops = 3;
    let e = run(&doc, 0, &clip, &opts);
    let got = &content(&e.state)[0];
    assert_eq!(&got[..9], &[10.0, 20.0, 30.0, 10.0, 20.0, 30.0, 10.0, 20.0, 30.0]);
    assert_eq!(got.len(), 17);
    opts.mode = MixMode::Overlap;
    opts.loops = 2;
    let e = run(&doc, 1, &clip, &opts);
    assert_eq!(content(&e.state)[0], vec![1.0, 12.0, 23.0, 34.0, 15.0, 26.0, 37.0, 8.0]);
}
