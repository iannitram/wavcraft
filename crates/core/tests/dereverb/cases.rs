//! DeReverb behavior, chunking, stereo parity, and undo tests.

use super::*;

#[test]
fn full_amount_cuts_the_tail_and_keeps_the_bursts() {
    let tmp = TempDir::new("tail");
    let wet = reverberate(&dry(1), 2);
    let d = doc(&tmp.0, std::slice::from_ref(&wet));
    let out = read_all(&run(&d, 0..FRAMES as u64, 100.0), 0);
    let ((gw, bw), (go, bo)) = (gap_and_burst(&wet), gap_and_burst(&out));
    let (gap_drop, burst_drop) = (db(gw / go), db(bw / bo));
    println!("gap drop {gap_drop:.2} dB, burst drop {burst_drop:.2} dB");
    assert!(gap_drop >= 6.0, "the tail dropped only {gap_drop:.2} dB");
    assert!(burst_drop <= 2.0, "the bursts dropped {burst_drop:.2} dB");
}

#[test]
fn amount_zero_is_a_pass_through() {
    let tmp = TempDir::new("zero");
    let wet = reverberate(&dry(3), 4);
    let d = doc(&tmp.0, std::slice::from_ref(&wet));
    let out = read_all(&run(&d, 7_000..150_000, 0.0), 0);
    let err: f64 = out.iter().zip(&wet).map(|(a, b)| f64::from(a - b).powi(2)).sum();
    assert!((err / out.len() as f64).sqrt() < 1e-4);
}

#[test]
fn a_range_of_three_chunks_from_a_non_zero_frame_equals_one_pass() {
    let tmp = TempDir::new("chunks");
    let wet = reverberate(&dry(5), 6);
    let d = doc(&tmp.0, &[wet]);
    let start = 3_001u64;
    let end = start + 2 * BLOCK_FRAMES as u64 + 9_000;
    // Through the seam: three 64 K chunks.
    let seam = read_all(&run(&d, start..end, 100.0), 0);
    // One pass: a single call of the run over the whole range.
    let e = effects::find("dereverb").unwrap();
    let ctx = RunContext { doc: &d, range: start..end, channels: vec![0], sample_rate: RATE };
    let mut one = e.begin(&params(100.0), &ctx).unwrap().expect("a run");
    let all = {
        let mut v = vec![0.0f32; (end - start) as usize];
        d.read(0, start, &mut v).unwrap();
        v
    };
    let mut whole = vec![0.0f32; all.len()];
    one.process(0, &[&all], &mut [&mut whole]).unwrap();
    let max = whole.iter().zip(&seam[start as usize..end as usize]).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(max <= 1e-5, "chunked differs from one pass by {max}");
    // Outside the range nothing changed.
    let orig = read_all(&d, 0);
    assert_eq!(&seam[..start as usize], &orig[..start as usize]);
    assert_eq!(&seam[end as usize..], &orig[end as usize..]);
}

#[test]
fn mono_and_stereo_both_work_and_stereo_channels_match_their_mono() {
    let tmp = TempDir::new("stereo");
    let l = reverberate(&dry(7), 8);
    let r = reverberate(&dry(9), 10);
    let mono_l = read_all(&run(&doc(&tmp.0.join("a"), std::slice::from_ref(&l)), 0..FRAMES as u64, 100.0), 0);
    let stereo = run(&doc(&tmp.0.join("b"), &[l, r.clone()]), 0..FRAMES as u64, 100.0);
    let mono_r = read_all(&run(&doc(&tmp.0.join("c"), &[r]), 0..FRAMES as u64, 100.0), 0);
    let diff = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
    assert!(diff(&read_all(&stereo, 0), &mono_l) <= 1e-6);
    assert!(diff(&read_all(&stereo, 1), &mono_r) <= 1e-6);
}

#[test]
fn it_is_one_undo_step_named_for_the_effect() {
    let tmp = TempDir::new("undo");
    let wet = reverberate(&dry(11), 12);
    let d = doc(&tmp.0, std::slice::from_ref(&wet));
    let mut e = Editor::new(History::new(d, u64::MAX));
    e.crossfades = Crossfades::NONE;
    let i = match by_name("effect.dereverb").expect("registered").id {
        ActionId::Effect(i) => i,
        other => panic!("{other:?}"),
    };
    let out = e.run_effect(i, params(100.0), 0..FRAMES as u64).unwrap();
    assert!(out.doc_changed);
    assert_eq!(e.history.undo_label(), Some("DeReverb"));
    assert_ne!(read_all(e.history.current(), 0), wet);
    e.history.undo().unwrap();
    assert_eq!(read_all(e.history.current(), 0), wet);
}
