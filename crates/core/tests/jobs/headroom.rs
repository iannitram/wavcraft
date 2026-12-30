//! Tests for B012 floating-point headroom preservation across edits and save.

use super::*;

/// B012: +6 dB then -6 dB gets the original back; the +6 dB step holds samples above full scale
/// as they are, not clipped.
#[test]
fn b012_samples_above_full_scale_are_kept_and_plus_6_then_minus_6_db_returns_the_original() {
    let t = TempDir::new("headroom");
    let frames = BLOCK_FRAMES * 2 + 5;
    let original = wave(frames, 0.9);
    let doc = Arc::new(doc_from(&t.0, &original));
    let cancel = AtomicBool::new(false);
    let up = edit::replace_range(&doc, 0..frames as u64, ChannelMask::ALL, "+6 dB", Crossfades::NONE, &cancel, gain(6.0)).unwrap();
    let peak = content(&up.state).iter().flatten().fold(0f32, |m, x| m.max(x.abs()));
    assert!(peak > 1.7, "0.9 x +6 dB is about 1.8 and is stored as it is, got {peak}");
    let up_state = Arc::new(up.state);
    let down = edit::replace_range(&up_state, 0..frames as u64, ChannelMask::ALL, "-6 dB", Crossfades::NONE, &cancel, gain(-6.0)).unwrap();
    for (a, b) in content(&down.state).iter().flatten().zip(original.iter().flatten()) {
        assert!((a - b).abs() <= 1e-6, "{a} vs {b}");
    }
}

/// Exact version: gains of 2 and 0.5 are exact in f32, so the round trip is bit-identical.
#[test]
fn b012_an_exact_gain_round_trip_is_bit_identical() {
    let t = TempDir::new("exact");
    let frames = BLOCK_FRAMES + 77;
    let original = wave(frames, 0.99);
    let doc = Arc::new(doc_from(&t.0, &original));
    let cancel = AtomicBool::new(false);
    let scale = |k: f32| {
        move |_: u64, i: &[&[f32]], o: &mut [&mut [f32]]| -> io::Result<()> {
            for (a, b) in i.iter().zip(o.iter_mut()) {
                for (x, y) in a.iter().zip(b.iter_mut()) {
                    *y = x * k;
                }
            }
            Ok(())
        }
    };
    let up = Arc::new(edit::replace_range(&doc, 0..frames as u64, ChannelMask::ALL, "x2", Crossfades::NONE, &cancel, scale(2.0)).unwrap().state);
    assert!(content(&up).iter().flatten().any(|x| x.abs() > 1.5));
    let down = edit::replace_range(&up, 0..frames as u64, ChannelMask::ALL, "x0.5", Crossfades::NONE, &cancel, scale(0.5)).unwrap();
    let a: Vec<u32> = content(&down.state).iter().flatten().map(|x| x.to_bits()).collect();
    let b: Vec<u32> = original.iter().flatten().map(|x| x.to_bits()).collect();
    assert_eq!(a, b);
}

/// B012: the audio is only limited at Save: integer formats clamp to full scale, and 32-bit
/// float keeps the value.
#[test]
fn b012_save_converts_hot_samples_to_the_target_format() {
    let t = TempDir::new("save");
    let data = vec![vec![1.5f32, -1.5, 0.5, 0.0, 2.0, -3.0]];
    let doc = doc_from(&t.0.join("s"), &data);
    for (ty, name) in [(SampleType::Int16, "a16.wav"), (SampleType::Int24, "a24.wav"), (SampleType::Float32, "f32.wav")] {
        let out = t.0.join(name);
        save_wav(&doc, &out, ty, &mut |_| {}).unwrap();
        let opts = OpenOptions { sessions_root: Some(t.0.join(format!("r-{name}"))), ..OpenOptions::default() };
        let reopened = open(&out, &opts, &mut |_| {}, &AtomicBool::new(false)).unwrap();
        let got = content(&reopened).remove(0);
        match ty {
            SampleType::Float32 => assert_eq!(got, data[0], "float keeps values above full scale"),
            _ => {
                assert!((got[0] - 1.0).abs() < 1e-3 && (got[1] + 1.0).abs() < 1e-3, "clamped to full scale at save: {got:?}");
                assert!(got.iter().all(|x| x.abs() <= 1.0));
                assert!((got[2] - 0.5).abs() < 1e-3);
            }
        }
    }
}
