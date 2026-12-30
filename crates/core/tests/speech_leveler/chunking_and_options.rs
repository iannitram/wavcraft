//! Tests for chunked parity, undo, offsets, noise gate, and compressor.

use super::*;

#[test]
fn chunked_equals_unchunked() {
    let tmp = TempDir::new("chunks");
    let mut x = speechlike(3, -30.0);
    x.extend(speechlike(3, -10.0));
    let y: Vec<f32> = x.iter().rev().map(|v| v * 0.7).collect();
    assert!(x.len() > 4 * BLOCK_FRAMES);
    let d = doc(&tmp.0, &[x.clone(), y.clone()]);
    let p = params(-18.0, 80.0, 12.0, 12.0, -45.0);
    let chunked = level(&d, &p, 0..0);
    // The same run fed the whole file in one call.
    let ctx = effects::RunContext { doc: &d, range: 0..d.len_frames(), channels: vec![0, 1], sample_rate: RATE };
    let mut run = leveler().begin(&p, &ctx).unwrap().expect("the leveler keeps state in a run");
    let (mut o0, mut o1) = (vec![0.0f32; x.len()], vec![0.0f32; x.len()]);
    run.process(0, &[&x, &y], &mut [&mut o0, &mut o1]).unwrap();
    for (c, want) in [(0, o0), (1, o1)] {
        let got = read(&chunked, c);
        let worst = got.iter().zip(&want).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        assert!(worst <= 1e-5, "channel {c}: chunked differs by {worst}");
    }
}

#[test]
fn one_undo_restores_and_the_step_is_named() {
    let tmp = TempDir::new("undo");
    let x = speechlike(2, -30.0);
    let d = doc(&tmp.0, std::slice::from_ref(&x));
    let mut e = Editor::new(History::new(d, u64::MAX));
    e.crossfades = Crossfades::NONE;
    let i = effects::all().iter().position(|f| f.id() == "speech_leveler").unwrap() as u16;
    let out = e.run_effect(i, params(-18.0, 100.0, 12.0, 12.0, -45.0), 0..0).unwrap();
    assert!(out.doc_changed);
    assert_eq!(e.history.undo_label(), Some("Speech Volume Leveler"));
    assert_ne!(read(e.history.current(), 0), x);
    e.run(wavcraft_core::actions::ActionId::Undo, 0..0).unwrap();
    assert_eq!(read(e.history.current(), 0), x);
}

#[test]
fn a_selection_not_at_frame_zero_is_levelled_and_the_rest_untouched() {
    let tmp = TempDir::new("offset");
    let x = speechlike(4, -30.0);
    let d = doc(&tmp.0, std::slice::from_ref(&x));
    let n = RATE as u64;
    let out = read(&level(&d, &params(-18.0, 100.0, 30.0, 30.0, -45.0), n..4 * n), 0);
    assert!(out[..n as usize].iter().zip(&x).all(|(a, b)| a.to_bits() == b.to_bits()), "before the selection is untouched");
    let tail = rms_db(&out[3 * n as usize..]);
    assert!((tail + 18.0).abs() <= 3.0, "the selection ends at {tail:.2} dB");
}

#[test]
fn the_noise_gate_fades_a_gap_of_noise_and_leaves_the_talk() {
    let tmp = TempDir::new("noise-gate");
    let mut x = speechlike(2, -18.0);
    x.extend(noise(2, -90.0));
    let d = doc(&tmp.0, std::slice::from_ref(&x));
    let mut p = params(-18.0, 0.0, 12.0, 12.0, -80.0);
    p[wavcraft_core::effects::speech_leveler::NOISE_GATE] = 1.0;
    let out = read(&level(&d, &p, 0..0), 0);
    let n = RATE as usize;
    let gap = rms_db(&out[3 * n..4 * n]) - rms_db(&x[3 * n..4 * n]);
    assert!(gap < -40.0, "the gap fell only {gap:.1} dB");
    let talk = rms_db(&out[n..2 * n]) - rms_db(&x[n..2 * n]);
    assert!(talk.abs() < 0.5, "the talk moved {talk:.2} dB");
}

#[test]
fn the_compressor_holds_the_level_under_its_threshold() {
    let tmp = TempDir::new("comp");
    let x = speechlike(3, -10.0);
    let d = doc(&tmp.0, std::slice::from_ref(&x));
    let mut p = params(-10.0, 100.0, 12.0, 30.0, -80.0);
    p[wavcraft_core::effects::speech_leveler::COMPRESSOR] = 1.0;
    p[wavcraft_core::effects::speech_leveler::COMP_THRESHOLD] = -18.0;
    let out = read(&level(&d, &p, 0..0), 0);
    let n = RATE as usize;
    let end = rms_db(&out[2 * n..]);
    assert!(end < -14.0, "a 4:1 compressor 8 dB under the level ends at {end:.2} dB");
}
