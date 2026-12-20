//! Tests for silent busy/empty buffers, muting, and live input monitoring.

use std::sync::atomic::Ordering;

use wavcraft_core::AudioBuffer;
use wavcraft_core::record::MonitorRing;

use super::super::callback::{monitor_sample, render};
use super::{doc_of, play, playback, shared_with};

#[test]
fn a_busy_or_empty_buffer_is_silence() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.5; 100]] });
    let shared = shared_with(&state);
    play(&shared, &state, 0.0, 100.0);
    let mut out = vec![1.0f32; 16];
    {
        let _held = shared.state.lock().unwrap();
        render(&shared, &mut out, 2, 48_000.0);
    }
    assert!(out.iter().all(|v| *v == 0.0), "the state is held: silence, no blocking");
    shared.channels.store(0, Ordering::Relaxed);
    render(&shared, &mut out, 2, 48_000.0);
    assert!(out.iter().all(|v| *v == 0.0), "no document: silence");
}

/// C024: while muted (a take is being recorded) the callback writes silence even mid-play, and
/// the playhead does not move.
#[test]
fn muted_is_silence() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.5; 100]] });
    let shared = shared_with(&state);
    play(&shared, &state, 0.0, 100.0);
    shared.muted.store(true, Ordering::Relaxed);
    let mut out = vec![1.0f32; 16];
    render(&shared, &mut out, 2, 48_000.0);
    assert!(out.iter().all(|v| *v == 0.0));
    assert_eq!(playback(&shared).pos, 0.0, "the playhead does not move");
    shared.muted.store(false, Ordering::Relaxed);
    render(&shared, &mut out, 2, 48_000.0);
    assert!(out.iter().any(|v| *v != 0.0));
}

/// C025: the monitored input is added to the output (a mono input on every channel); with
/// nothing playing it is heard alone, then silence once the ring runs dry. A busy slot is
/// skipped, not waited for.
#[test]
fn the_monitored_input_is_heard_and_never_blocks() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.25; 100]] });
    let shared = shared_with(&state);
    let ring = MonitorRing::new(64, 1);
    ring.push(&[0.5, 0.5, 0.5]);
    *shared.monitor.lock().unwrap() = Some(ring.clone());
    let mut out = vec![9.0f32; 8];
    render(&shared, &mut out, 2, 48_000.0);
    assert_eq!(out, [0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.0, 0.0]);
    assert_eq!(ring.underrun_frames(), 1);
    let _held = shared.monitor.lock().unwrap();
    let mut out = vec![0.0f32; 4];
    render(&shared, &mut out, 2, 48_000.0);
    assert!(out.iter().all(|v| *v == 0.0), "busy slot: silence, no blocking");
}

#[test]
fn monitoring_maps_channels_and_clamps_integer_output() {
    assert_eq!(monitor_sample(&[0.5], 3, 4), 0.5);
    assert_eq!(monitor_sample(&[0.2, 0.4], 0, 1), (0.2 + 0.4) / 2.0);
    assert_eq!(monitor_sample(&[0.2, 0.4, 0.6], 2, 2), 0.6);
    assert_eq!(monitor_sample(&[0.2, 0.4], 3, 4), 0.0, "no input channel for an output channel");
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0; 10]] });
    let shared = shared_with(&state);
    let ring = MonitorRing::new(16, 1);
    ring.push(&[2.0]);
    *shared.monitor.lock().unwrap() = Some(ring);
    let mut out = vec![0i16; 2];
    render(&shared, &mut out, 1, 48_000.0);
    assert_eq!(out[0], i16::MAX, "clamped, not wrapped");
}
