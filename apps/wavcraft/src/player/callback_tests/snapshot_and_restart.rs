//! Tests for playback-snapshot rack decisions and stale-callback restart protection.

use wavcraft_core::AudioBuffer;
use wavcraft_core::rack::RackProcessor;

use super::super::callback::{render, render_with, run_rack};
use super::{doc_of, play, playback, rack_of, shared_with};

#[test]
fn the_rack_decision_uses_the_rendered_playback_snapshot() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.5; 1000]] });
    let shared = shared_with(&state);
    let mut out = vec![0.0f32; 64];
    assert!(!render(&shared, &mut out, 1, 48_000.0));
    assert!(out.iter().all(|v| *v == 0.0));

    play(&shared, &state, 0.0, 1000.0);
    assert!(render(&shared, &mut out, 1, 48_000.0));
    assert!(out.iter().all(|v| *v == 0.5));

    // Stop after the rendering snapshot: this buffer still played and must get the rack,
    // even though the live state is now stopped. The following silent buffer must skip it.
    let was_playing = render_with(&shared, &mut out, 1, 48_000.0, || shared.halt(), || {});
    assert!(!playback(&shared).playing);
    assert!(was_playing);
    let cfg = rack_of(&[("invert", None)]);
    let mut rack = RackProcessor::new(&cfg, 1, 48_000).unwrap();
    if was_playing {
        run_rack(&mut rack, &mut out, 1);
    }
    assert!(out.iter().all(|v| *v == -0.5), "the rendered buffer gets the rack despite Stop");
    assert!(!render(&shared, &mut out, 1, 48_000.0));
    assert!(out.iter().all(|v| *v == 0.0));
}

#[test]
fn a_stale_callback_does_not_overwrite_a_restart() {
    let ramp: Vec<f32> = (0..1000).map(|i| i as f32).collect();
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![ramp] });
    let shared = shared_with(&state);
    play(&shared, &state, 0.0, 1000.0);
    let mut out = vec![0.0f32; 64];
    render_with(
        &shared,
        &mut out,
        1,
        48_000.0,
        || {
            shared.start(500.0, 1000.0);
        },
        || {},
    );
    assert_eq!(playback(&shared).pos, 500.0);
    assert!(playback(&shared).playing);
}

#[test]
fn a_stale_callback_does_not_clear_a_restart_at_end_of_range() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0f32; 1000]] });
    let shared = shared_with(&state);
    play(&shared, &state, 10.0, 20.0);
    let mut out = vec![0.0f32; 64];
    render_with(
        &shared,
        &mut out,
        1,
        48_000.0,
        || {
            shared.start(500.0, 1000.0);
        },
        || {},
    );
    assert!(playback(&shared).playing);
    assert_eq!(playback(&shared).pos, 500.0);
}

#[test]
fn play_bump_window_is_not_clobbered() {
    let ramp: Vec<f32> = (0..1000).map(|i| (i + 1) as f32).collect();
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![ramp] });
    let shared = shared_with(&state);
    play(&shared, &state, 0.0, 1000.0);
    let mut out = vec![0.0f32; 64];
    shared.start_with(500.0, 1000.0, || {
        render_with(&shared, &mut out, 1, 48_000.0, || {}, || {});
        assert!(out.iter().all(|v| *v == 0.0));
    });
    assert_eq!(playback(&shared).pos, 500.0);
    assert!(playback(&shared).playing);
}
