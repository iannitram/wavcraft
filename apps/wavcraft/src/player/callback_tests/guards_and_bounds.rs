//! Tests for device picking, zero-channel guards, invalid rates, and `u64::MAX` math.

use std::sync::atomic::Ordering;

use wavcraft_core::AudioBuffer;
use wavcraft_core::rack::RackProcessor;

use super::super::callback::{record_output_levels, render_with, run_rack};
use super::super::devices::pick;
use super::super::state::Shared;
use super::{doc_of, play, playback, rack_of, shared_with};

#[test]
fn a_wanted_device_is_found_by_name_or_the_default_is_used() {
    let names: Vec<String> = ["Built-in", "USB Interface", "HDMI"].iter().map(|s| s.to_string()).collect();
    assert_eq!(pick(Some("USB Interface"), &names), Some(1));
    assert_eq!(pick(Some("Gone"), &names), None, "an unplugged device falls back to the default");
    assert_eq!(pick(None, &names), None);
}

#[test]
fn record_output_levels_guards_zero_channels_and_partial_trailing_frames() {
    let shared = Shared::new();
    record_output_levels(&shared, &[0.5f32, -0.75], 0);
    assert_eq!(shared.levels.take(), [0.0, 0.0]);
    assert_eq!(shared.levels.take_energy(), [(0.0, 0), (0.0, 0)]);

    // Three samples on a stereo buffer: one full frame plus a trailing partial sample that must not panic.
    record_output_levels(&shared, &[0.25f32, -0.5, 0.9], 2);
    assert_eq!(shared.levels.take(), [0.25, 0.5]);
    let energy = shared.levels.take_energy();
    assert_eq!(energy[0].1, 1);
    assert_eq!(energy[1].1, 1);

    // Fewer samples than one full frame: ignored cleanly.
    record_output_levels(&shared, &[0.9f32], 2);
    assert_eq!(shared.levels.take(), [0.0, 0.0]);
}

#[test]
fn run_rack_and_render_with_return_early_on_zero_channels() {
    let cfg = rack_of(&[("invert", None)]);
    let mut rack = RackProcessor::new(&cfg, 2, 48_000).unwrap();
    let mut rack_out = vec![0.25f32, -0.5];
    run_rack(&mut rack, &mut rack_out, 0);
    assert_eq!(rack_out, [0.25, -0.5]);

    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.5; 1000]] });
    let shared = shared_with(&state);
    play(&shared, &state, 0.0, 1000.0);
    let mut out = vec![0.5f32; 8];
    assert!(!render_with(&shared, &mut out, 0, 48_000.0, || {}, || {}));
    assert!(out.iter().all(|v| *v == 0.0));
    assert_eq!(playback(&shared).pos, 0.0);
}

#[test]
fn render_with_guards_invalid_device_rate() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.5; 1000]] });
    let shared = shared_with(&state);
    play(&shared, &state, 0.0, 1000.0);
    for bad_rate in [0.0, -48_000.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut out = vec![0.75f32; 16];
        assert!(!render_with(&shared, &mut out, 2, bad_rate, || {}, || {}));
        assert!(out.iter().all(|v| *v == 0.0), "invalid device_rate {bad_rate} must output silence");
        assert_eq!(playback(&shared).pos, 0.0, "position must not advance for invalid device_rate {bad_rate}");
    }
}

#[test]
fn render_with_handles_u64_max_index_math_without_overflow() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.5; 64]] });
    let shared = shared_with(&state);
    {
        let mut st = shared.state.lock().unwrap();
        st.generation = 1;
        st.playing = true;
        st.pos = u64::MAX as f64;
        st.end = f64::INFINITY;
        st.speed = 1.0;
    }
    shared.ready_generation.store(1, Ordering::Release);
    shared.filled_to.store(u64::MAX, Ordering::Release);

    let mut out = vec![0.0f32; 8];
    assert!(render_with(&shared, &mut out, 2, 48_000.0, || {}, || {}));
    assert_eq!(shared.underruns.load(Ordering::Relaxed), 0);

    // Underrun path at u64::MAX must also avoid overflow.
    shared.filled_to.store(u64::MAX - 1, Ordering::Release);
    assert!(render_with(&shared, &mut out, 2, 48_000.0, || {}, || {}));
    assert_eq!(shared.underruns.load(Ordering::Relaxed), 1);
}
