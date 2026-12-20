//! Tests for range playback, ring priming, sample-rate conversion, and channel downmixing.

use wavcraft_core::AudioBuffer;

use super::super::callback::render;
use super::super::read_ahead::begin;
use super::super::state::Downmix;
use super::{doc_of, play, playback, shared_with};

#[test]
fn plays_the_range_then_stops_with_silence() {
    let ramp: Vec<f32> = (0..100).map(|i| i as f32 / 100.0).collect();
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![ramp.clone(), ramp.iter().map(|v| -v).collect()] });
    let shared = shared_with(&state);
    let mut out = vec![9.0f32; 40];
    render(&shared, &mut out, 2, 48_000.0);
    assert!(out.iter().all(|v| *v == 0.0), "stopped: silence");
    play(&shared, &state, 10.0, 20.0);
    render(&shared, &mut out, 2, 48_000.0);
    // Frames 10..20, left and right, then silence for the rest of the buffer.
    for k in 0..10 {
        assert_eq!((out[2 * k], out[2 * k + 1]), (ramp[10 + k], -ramp[10 + k]), "frame {k}");
    }
    assert!(out[20..].iter().all(|v| *v == 0.0));
    assert!(!playback(&shared).playing, "stops at the end of the range");
    assert_eq!(playback(&shared).pos, 20.0);
}

#[test]
fn a_play_is_silent_until_its_ring_is_primed() {
    let ramp: Vec<f32> = (0..100).map(|i| 0.5 + i as f32 / 200.0).collect();
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![ramp.clone()] });
    let shared = shared_with(&state);
    let generation = shared.start(0.0, 100.0);
    let mut out = vec![9.0f32; 8];
    render(&shared, &mut out, 1, 48_000.0);
    assert!(out.iter().all(|v| *v == 0.0), "not primed for this play: silence");
    let feed = begin(&shared, &state, generation);
    render(&shared, &mut out, 1, 48_000.0);
    assert_eq!(out[0], ramp[0]);
    drop(feed);
}

#[test]
fn mono_plays_on_both_speakers_and_rates_are_converted() {
    let ramp: Vec<f32> = (0..1000).map(|i| i as f32).collect();
    let state = doc_of(AudioBuffer { sample_rate: 24_000, channels: vec![ramp] });
    let shared = shared_with(&state);
    play(&shared, &state, 0.0, 1000.0);
    // A 48 kHz device plays a 24 kHz file at half a file frame per device frame, on 4 channels.
    let mut out = vec![0.0f32; 4 * 8];
    render(&shared, &mut out, 4, 48_000.0);
    for k in 0..8 {
        let want = k as f32 * 0.5;
        assert_eq!(out[4 * k..4 * k + 4], [want, want, 0.0, 0.0], "frame {k}");
    }
    // The end of the range is clamped to the file, and integer formats convert.
    play(&shared, &state, 998.0, 1e12);
    let mut ints = vec![7i16; 8];
    render(&shared, &mut ints, 1, 24_000.0);
    assert!(ints[0] != 0 && ints[1] != 0 && ints[2..].iter().all(|v| *v == 0), "{ints:?}");
}

/// Regression: a one-channel device played only the file's left channel.
#[test]
fn a_mono_device_gets_every_channel_of_the_file() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0; 100], vec![0.5; 100]] });
    let shared = shared_with(&state);
    play(&shared, &state, 0.0, 100.0);
    let mut out = vec![9.0f32; 16];
    render(&shared, &mut out, 1, 48_000.0);
    assert!(out.iter().all(|v| *v == 0.25), "left silent, right at 0.5: {out:?}");
}

/// A134: a 5.1 file folds to stereo by the documented table; an unlabelled many-channel
/// file plays its first two channels.
#[test]
fn many_channels_fold_down_to_two() {
    // Channel c holds the constant (c + 1) / 100.
    let file = |n: usize| doc_of(AudioBuffer { sample_rate: 48_000, channels: (0..n).map(|c| vec![(c + 1) as f32 / 100.0; 64]).collect() });
    let state = file(6);
    let shared = shared_with(&state);
    *shared.downmix.lock().unwrap() = Downmix::for_file(Some(0x3F), 6);
    play(&shared, &state, 0.0, 64.0);
    let mut out = vec![0.0f32; 8];
    render(&shared, &mut out, 2, 48_000.0);
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let left = (0.01 + s * 0.03 + s * 0.05) / (1.0 + 2.0 * s);
    let right = (0.02 + s * 0.03 + s * 0.06) / (1.0 + 2.0 * s);
    assert!((out[0] - left).abs() < 1e-6 && (out[1] - right).abs() < 1e-6, "{out:?} vs {left} {right}");
    // Mono device: the mean of the two sides. A 4-channel device keeps 2 and 3 silent.
    play(&shared, &state, 0.0, 64.0);
    let mut mono = vec![0.0f32; 4];
    render(&shared, &mut mono, 1, 48_000.0);
    assert!((mono[0] - (left + right) * 0.5).abs() < 1e-6);
    play(&shared, &state, 0.0, 64.0);
    let mut four = vec![9.0f32; 8];
    render(&shared, &mut four, 4, 48_000.0);
    assert_eq!(four[2..4], [0.0, 0.0]);
    // 32 unlabelled channels: the first two.
    let state = file(32);
    let shared = shared_with(&state);
    *shared.downmix.lock().unwrap() = Downmix::for_file(None, 32);
    play(&shared, &state, 0.0, 64.0);
    let mut out = vec![0.0f32; 8];
    render(&shared, &mut out, 2, 48_000.0);
    assert!((out[0] - 0.01).abs() < 1e-6 && (out[1] - 0.02).abs() < 1e-6, "{out:?}");
}
