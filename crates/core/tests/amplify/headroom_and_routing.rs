//! Amplify channel mask, selection, float headroom, and action routing tests.

use super::*;

#[test]
fn amplify_respects_active_channel_mask() {
    let t = TempDir::new("mask");
    let s = store(&t.0);
    let doc = doc_from(&s, &[vec![0.5; 1000], vec![0.5; 1000]]);
    let cancel = AtomicBool::new(false);
    let params = [-20.0, 20.0, 0.0];
    let edit = effects::apply(&Amplify, &params, &doc, 0..0, ChannelMask::only(1), Crossfades::NONE, &cancel).unwrap();
    let c = content(&edit.state);
    assert!(c[0].iter().all(|&v| (v - 0.5).abs() < 1e-6), "inactive left channel stays untouched");
    assert!(c[1].iter().all(|&v| (v - 5.0).abs() < 1e-5), "active right channel uses right_db");
}

#[test]
fn amplify_selection_only_leaves_outside_frames_untouched() {
    let t = TempDir::new("selection");
    let s = store(&t.0);
    let doc = doc_from(&s, &[vec![0.4; 500]]);
    let cancel = AtomicBool::new(false);
    let params = [20.0, 0.0, 1.0];
    let edit = effects::apply(&Amplify, &params, &doc, 100..200, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    let c = content(&edit.state);
    assert!(c[0][..100].iter().all(|&v| (v - 0.4).abs() < 1e-6));
    assert!(c[0][100..200].iter().all(|&v| (v - 4.0).abs() < 1e-5));
    assert!(c[0][200..].iter().all(|&v| (v - 0.4).abs() < 1e-6));
}

#[test]
fn amplify_keeps_float_headroom_above_zero_dbfs_until_save() {
    let t = TempDir::new("headroom");
    let s = store(&t.0);
    let doc = doc_from(&s, &[vec![0.5; 1000]]);
    let cancel = AtomicBool::new(false);

    // +20 dB (10x) pushes 0.5 (-6.02 dBFS) up to 5.0 (+13.98 dBFS), well above 0 dBFS.
    let boosted = effects::apply(&Amplify, &[20.0, 0.0, 1.0], &doc, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    let boosted_samples = &content(&boosted.state)[0];
    assert!(boosted_samples.iter().all(|&v| (v - 5.0).abs() < 1e-5), "float headroom kept above 0 dBFS in DocState");

    // Attenuating by -20 dB recovers the original 0.5 without clipping distortion.
    let attenuated = effects::apply(&Amplify, &[-20.0, 0.0, 1.0], &boosted.state, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    let recovered = &content(&attenuated.state)[0];
    assert!(recovered.iter().all(|&v| (v - 0.5).abs() < 1e-5), "round-trip +20 dB then -20 dB recovers 0.5 unclipped");

    // Saving the +13.98 dBFS document to 32-bit float WAV keeps 5.0; saving to 16-bit PCM clamps at save time.
    let float_wav = t.0.join("float.wav");
    save_wav(&boosted.state, &float_wav, SampleType::Float32, &mut |_: f64| {}).unwrap();
    let reopened_float = reopen(&t.0, &float_wav, &cancel);
    assert!(content(&reopened_float)[0].iter().all(|&v| (v - 5.0).abs() < 1e-5));

    let pcm16_wav = t.0.join("pcm16.wav");
    save_wav(&boosted.state, &pcm16_wav, SampleType::Int16, &mut |_: f64| {}).unwrap();
    let reopened_pcm16 = reopen(&t.0, &pcm16_wav, &cancel);
    let max_int16 = 32767.0_f32 / 32768.0_f32;
    assert!(content(&reopened_pcm16)[0].iter().all(|&v| (v - max_int16).abs() < 1e-6));
}

#[test]
fn effect_amplify_action_resolves_to_the_registry_effect_once() {
    let action = by_name("effect.amplify").expect("registry Amplify action exists");
    let wavcraft_core::actions::ActionId::Effect(i) = action.id else {
        panic!("effect.amplify must resolve to a registry effect action");
    };
    assert_eq!(effects::all()[i as usize].id(), "amplify");
    assert_eq!(wavcraft_core::actions::all_actions().filter(|a| a.name == "effect.amplify").count(), 1);
}

#[test]
fn c2_amplify_on_the_left_only_leaves_the_right_bit_identical() {
    let t = TempDir::new("c2-left-only");
    let s = store(&t.0);
    let left_orig: Vec<f32> = (0..1000).map(|i| i as f32 / 1000.0).collect();
    let right_orig: Vec<f32> = (0..1000).map(|i| -(i as f32) / 1000.0).collect();
    let doc = doc_from(&s, &[left_orig.clone(), right_orig.clone()]);
    let cancel = AtomicBool::new(false);
    let params = [-20.0, 20.0, 0.0];
    let edit = effects::apply(&Amplify, &params, &doc, 100..200, ChannelMask::only(0), Crossfades::NONE, &cancel).unwrap();
    let c = content(&edit.state);

    assert_eq!(c[0].len(), 1000, "length unchanged");
    assert_eq!(c[1].len(), 1000, "right length unchanged");
    for (got, orig) in c[1].iter().zip(right_orig.iter()) {
        assert_eq!(got.to_bits(), orig.to_bits(), "right channel is bit-identical");
    }
    assert!((c[0][150] - 0.1 * left_orig[150]).abs() <= 1e-6, "left[150] is 0.1 times the original");
    assert_eq!(c[0][50].to_bits(), left_orig[50].to_bits(), "left[50] unchanged");
}
