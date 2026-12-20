#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use wavcraft_core::DocState;
use wavcraft_core::doc::edit::ChannelMask;
use wavcraft_core::effects::Amplify;
use wavcraft_core::record::MonitorRing;
use wavcraft_core::{AudioBuffer, Document};

use super::EffectPreview;

fn doc_at(rate: u32, channels: Vec<Vec<f32>>) -> DocState {
    Document::from_buffer(AudioBuffer { sample_rate: rate, channels }).unwrap().state
}

fn doc_of(channels: Vec<Vec<f32>>) -> DocState {
    doc_at(48_000, channels)
}

fn sine(freq: f64, rate: u32, frames: usize) -> Vec<f32> {
    (0..frames).map(|i| (2.0 * std::f64::consts::PI * freq * i as f64 / f64::from(rate)).sin() as f32).collect()
}

fn crossings(x: &[f32]) -> usize {
    x.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count()
}

/// Read `want` frames from a mono ring, waiting for the worker. Panics after 10 seconds.
fn read_frames(ring: &MonitorRing, want: usize) -> Vec<f32> {
    let mut out = Vec::new();
    let mut buf = vec![0.0f32; 480];
    let start = Instant::now();
    while out.len() < want {
        let got = ring.pop_into(&mut buf);
        out.extend_from_slice(&buf[..got]);
        if got == 0 {
            thread::sleep(Duration::from_millis(1));
        }
        if start.elapsed() > Duration::from_secs(10) {
            panic!("the preview worker produced {} of {} frames in 10 s", out.len(), want);
        }
    }
    out.truncate(want);
    out
}

#[test]
fn e6_worker_loops_selection() {
    let ramp: Vec<f32> = (0..4800).map(|i| i as f32 / 4800.0).collect();
    let doc = doc_of(vec![ramp.clone()]);
    let worker = EffectPreview::start(doc, &Amplify, vec![0.0, 0.0, 1.0], 0..4800, ChannelMask::ALL).unwrap();
    let ring = worker.ring();
    let got = read_frames(&ring, 9600);
    let mut want = ramp.clone();
    want.extend_from_slice(&ramp);
    assert_eq!(got, want);
    assert_eq!(ring.overflow_frames(), 0);
}

#[test]
fn e6_worker_applies_new_params_within_100_ms() {
    let doc = doc_of(vec![vec![0.5f32; 4800]]);
    let worker = EffectPreview::start(doc, &Amplify, vec![0.0, 0.0, 1.0], 0..4800, ChannelMask::ALL).unwrap();
    let ring = worker.ring();
    let before = read_frames(&ring, 480);
    assert!(before.iter().all(|&v| v == 0.5));
    worker.set_params(vec![-6.020_599_913_279_624, -6.020_599_913_279_624, 1.0]);
    let after = read_frames(&ring, 4800);
    let k = after.iter().position(|&v| (v - 0.25).abs() < 0.001).expect("the new gain never reached 0.25");
    assert!(k <= 4800, "the change took {k} frames");
    assert!(after[k..].iter().all(|&v| (v - 0.25).abs() < 0.001));
}

#[test]
fn e6_worker_reports_a_bad_selection() {
    let doc = doc_of(vec![vec![0.5f32; 100]]);
    let worker = EffectPreview::start(doc, &Amplify, vec![0.0, 0.0, 1.0], 0..1_000_000, ChannelMask::ALL).unwrap();
    let start = Instant::now();
    while worker.error().is_none() || worker.is_running() {
        assert!(start.elapsed() < Duration::from_secs(2), "no error reported and worker ended within 2 s");
        thread::sleep(Duration::from_millis(10));
    }
    assert!(worker.error().is_some());
    assert!(!worker.is_running());
}

#[test]
fn e6_worker_stops_on_drop() {
    let doc = doc_of(vec![vec![0.5f32; 4800]]);
    let worker = EffectPreview::start(doc, &Amplify, vec![0.0, 0.0, 1.0], 0..4800, ChannelMask::ALL).unwrap();
    let ring = worker.ring();
    thread::sleep(Duration::from_millis(50));
    // The worker's own clone of the ring goes away only when its thread ends, so the count
    // is 1 once drop has joined the thread. Without the join the worker still holds it.
    drop(worker);
    assert_eq!(Arc::strong_count(&ring), 1, "drop returned before the worker thread ended");
}

#[test]
fn e6_preview_resamples_44100_to_48000() {
    let doc = doc_at(44_100, vec![sine(1000.0, 44_100, 44_100)]);
    let worker = EffectPreview::start_at_rate(doc, &Amplify, vec![0.0, 0.0, 1.0], 0..44_100, ChannelMask::ALL, 48_000).unwrap();
    let got = read_frames(&worker.ring(), 480 + 48_000);
    let n = crossings(&got[480..]);
    assert!(n.abs_diff(2000) <= 2, "{n} zero crossings");
    assert_eq!(worker.out_rate(), 48_000);
}

#[test]
fn e6_preview_resamples_48000_to_44100() {
    let doc = doc_at(48_000, vec![sine(1000.0, 48_000, 48_000)]);
    let worker = EffectPreview::start_at_rate(doc, &Amplify, vec![0.0, 0.0, 1.0], 0..48_000, ChannelMask::ALL, 44_100).unwrap();
    let got = read_frames(&worker.ring(), 441 + 44_100);
    let n = crossings(&got[441..]);
    assert!(n.abs_diff(2000) <= 2, "{n} zero crossings");
}

#[test]
fn e6_preview_resampled_level_is_kept() {
    let doc = doc_at(44_100, vec![sine(1000.0, 44_100, 44_100)]);
    let worker = EffectPreview::start_at_rate(doc, &Amplify, vec![0.0, 0.0, 1.0], 0..44_100, ChannelMask::ALL, 48_000).unwrap();
    let ring = worker.ring();
    let got = read_frames(&ring, 480 + 48_000);
    let peak = got[480..].iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(peak > 0.98 && peak < 1.02, "peak {peak}");
    assert_eq!(ring.overflow_frames(), 0);
}

#[test]
fn e6_preview_same_rate_is_not_resampled() {
    let ramp: Vec<f32> = (0..4800).map(|i| i as f32 / 4800.0).collect();
    let doc = doc_at(48_000, vec![ramp.clone()]);
    let worker = EffectPreview::start_at_rate(doc, &Amplify, vec![0.0, 0.0, 1.0], 0..4800, ChannelMask::ALL, 48_000).unwrap();
    assert_eq!(read_frames(&worker.ring(), 4800), ramp);
}
