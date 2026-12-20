//! Tests for the parked sinc resampler and linear fallback behaviour.

use std::sync::atomic::Ordering;

use wavcraft_core::AudioBuffer;
use wavcraft_core::resample::Quality;

use super::super::callback::render;
use super::super::state::{Shared, quality_code, rebuild_resampler};
use super::{doc_of, play, shared_with};

/// Render `frames` device frames of mono output into one vector, buffer by buffer.
fn render_run(shared: &Shared, frames: usize, device_rate: f64) -> Vec<f32> {
    let mut all = Vec::new();
    while all.len() < frames {
        let mut out = vec![0.0f32; 64];
        render(shared, &mut out, 1, device_rate);
        all.extend(out);
    }
    all
}

/// f74: with the sinc resampler parked, a 44.1 kHz sine plays on a 48 kHz device at its own
/// frequency and level, the playhead stays in file frames, and both qualities do it.
#[test]
fn the_parked_sinc_resampler_converts_a_sine_out_of_the_ring() {
    let sine: Vec<f32> = (0..20_000).map(|i| (2.0 * std::f64::consts::PI * 1000.0 * i as f64 / 44_100.0).sin() as f32).collect();
    let state = doc_of(AudioBuffer { sample_rate: 44_100, channels: vec![sine] });
    for q in [Quality::High, Quality::Fast] {
        let shared = shared_with(&state);
        shared.quality.store(quality_code(q), Ordering::Relaxed);
        shared.device_rate.store(48_000, Ordering::Relaxed);
        rebuild_resampler(&shared);
        assert!(shared.resampler.lock().unwrap().is_some(), "{q:?}: a resampler is parked");
        play(&shared, &state, 0.0, 20_000.0);
        let out = render_run(&shared, 9_600, 48_000.0);
        assert_eq!(shared.underruns.load(Ordering::Relaxed), 0);
        let tol = if q == Quality::High { 2e-3 } else { 3e-2 };
        // Past the kernel's start-up (the first taps see silence before frame 0).
        let worst = out
            .iter()
            .enumerate()
            .skip(100)
            .map(|(n, v)| (f64::from(*v) - (2.0 * std::f64::consts::PI * 1000.0 * n as f64 / 48_000.0).sin()).abs())
            .fold(0.0, f64::max);
        assert!(worst < tol, "{q:?}: worst error {worst}");
        // 9,600 device frames are 8,820 file frames (the playhead is in file frames).
        assert!((shared.snapshot().pos - 8_820.0).abs() < 1e-6, "{}", shared.snapshot().pos);
    }
}

/// A play starting mid-file does not hear the previous play's audio through the kernel's tail:
/// frames before the play's start read as silence.
#[test]
fn the_kernel_does_not_read_an_earlier_plays_ring_contents() {
    let state = doc_of(AudioBuffer { sample_rate: 24_000, channels: vec![(0..4_000).map(|i| if i < 2_000 { -1.0 } else { 1.0 }).collect()] });
    let shared = shared_with(&state);
    shared.device_rate.store(48_000, Ordering::Relaxed);
    rebuild_resampler(&shared);
    play(&shared, &state, 0.0, 4_000.0);
    let _ = render_run(&shared, 64, 48_000.0);
    play(&shared, &state, 2_000.0, 4_000.0);
    let out = render_run(&shared, 192, 48_000.0);
    // The ring still holds -1.0 before frame 2,000 from the first play. Half a frame in, the
    // kernel's mass left of frame 2,000 (about 0.5) must read as silence: the sample is about
    // 1.13 (the step's overshoot), where that stale -1.0 would drag it to about 0.1.
    assert!(out[1] > 0.9, "{:?}", &out[..8]);
    assert!(out[150] > 0.99, "{}", out[150]);
}

/// Until a resampler for exactly this rate pair is parked, the callback interpolates linearly.
#[test]
fn a_stale_or_missing_resampler_falls_back_to_linear() {
    let ramp: Vec<f32> = (0..1000).map(|i| i as f32).collect();
    let state = doc_of(AudioBuffer { sample_rate: 24_000, channels: vec![ramp] });
    let shared = shared_with(&state);
    // Built for a 44.1 kHz device, played on a 48 kHz one.
    shared.device_rate.store(44_100, Ordering::Relaxed);
    rebuild_resampler(&shared);
    play(&shared, &state, 0.0, 1000.0);
    let out = render_run(&shared, 8, 48_000.0);
    assert_eq!(out[..8], [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5]);
}

#[test]
fn a_resampler_wider_than_the_ring_margin_is_not_parked() {
    let state = doc_of(AudioBuffer { sample_rate: 384_000, channels: vec![vec![0.0; 100]] });
    let shared = shared_with(&state);
    shared.device_rate.store(8_000, Ordering::Relaxed);
    rebuild_resampler(&shared);
    assert!(shared.resampler.lock().unwrap().is_none());
}
