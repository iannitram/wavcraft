use std::sync::atomic::Ordering;

use wavcraft_core::chanmap::ChannelMap;
use wavcraft_core::rack::{RackConfig, RackProcessor};
use wavcraft_core::record::MonitorRing;
use wavcraft_core::resample::Quality;
use wavcraft_core::{AudioBuffer, DocState, Document};

use super::callback::{device_callback, monitor_sample, render};
use super::read_ahead::{begin, fill_all};
use super::state::{Downmix, Playback, RING_CHANNELS, Shared, quality_code, rebuild_resampler};

/// A document holding `audio` in the store, as the app opens it.
fn doc_of(audio: AudioBuffer) -> DocState {
    Document::from_buffer(audio).unwrap().state
}

/// A shared player state with `state` loaded, as the read-ahead thread leaves it.
fn shared_with(state: &DocState) -> Shared {
    let shared = Shared::new();
    shared.rate.store(state.sample_rate(), Ordering::Relaxed);
    shared.channels.store(state.channel_count().min(RING_CHANNELS) as u32, Ordering::Relaxed);
    shared
}

/// Start a play the way `Player::play` and the read-ahead thread do, without the threads: prime
/// the ring for it, then fill it.
fn play(shared: &Shared, state: &DocState, from: f64, to: f64) {
    let generation = shared.start(from, to);
    let feed = begin(shared, state, generation);
    fill_all(shared, &feed);
}

fn playback(shared: &Shared) -> Playback {
    shared.snapshot()
}

fn rack_of(slots: &[(&str, Option<Vec<f64>>)]) -> RackConfig {
    let mut c = RackConfig::new();
    for (i, (id, p)) in slots.iter().enumerate() {
        c.set_slot(i, id, p.clone()).unwrap();
    }
    c
}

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

/// Set the channel map a play is rendered through (the text form, as the settings hold it).
fn set_map(shared: &Shared, text: &str) {
    let map = ChannelMap::parse(text).unwrap_or_default();
    *shared.map.lock().unwrap_or_else(|e| e.into_inner()) = map;
}

#[test]
fn a_channel_map_routes_stereo_to_outputs_three_and_four() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.25; 100], vec![-0.5; 100]] });
    let shared = shared_with(&state);
    set_map(&shared, "1:3,2:4");
    play(&shared, &state, 0.0, 100.0);
    let mut out = vec![9.0f32; 4 * 3];
    render(&shared, &mut out, 4, 48_000.0);
    for k in 0..3 {
        assert_eq!(out[4 * k..4 * k + 4], [0.0, 0.0, 0.25, -0.5], "frame {k}");
    }
}

#[test]
fn a_map_sums_channels_sharing_an_output_and_drops_those_off_the_device() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.25; 100], vec![0.5; 100]] });
    let shared = shared_with(&state);
    // Both on output 2 (summed); a mapping to output 9 on a 2-channel device is dropped.
    set_map(&shared, "1:2,2:2");
    play(&shared, &state, 0.0, 100.0);
    let mut out = vec![9.0f32; 4];
    render(&shared, &mut out, 2, 48_000.0);
    assert_eq!(out, [0.0, 0.75, 0.0, 0.75]);
    set_map(&shared, "1:9");
    play(&shared, &state, 0.0, 100.0);
    render(&shared, &mut out, 2, 48_000.0);
    assert!(out.iter().all(|v| *v == 0.0), "{out:?}");
}

/// f26: what the callback sends is what the Levels panel gets, per channel, without a lock.
#[test]
fn the_callback_records_the_peaks_it_sends() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0, 0.25, -0.5, 0.0], vec![0.0, 0.125, 0.0, -1.0]] });
    let shared = shared_with(&state);
    play(&shared, &state, 0.0, 4.0);
    let mut out = vec![0.0f32; 8];
    let mut rack = None;
    device_callback(&shared, &mut out, 2, 48_000.0, &mut rack);
    assert_eq!(shared.levels.take(), [0.5, 1.0]);
    assert_eq!(shared.levels.take(), [0.0, 0.0], "taking starts over");
    // A mono file shows on both bars; a stopped player records nothing.
    let mono = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0, 0.75]] });
    let shared = shared_with(&mono);
    play(&shared, &mono, 0.0, 2.0);
    device_callback(&shared, &mut out, 2, 48_000.0, &mut rack);
    assert_eq!(shared.levels.take(), [0.75, 0.75]);
    device_callback(&shared, &mut out, 2, 48_000.0, &mut rack);
    assert_eq!(shared.levels.take(), [0.0, 0.0]);
}

#[test]
fn the_levels_meter_records_post_rack_gain() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.5; 64]] });
    let shared = shared_with(&state);
    play(&shared, &state, 0.0, 64.0);
    let cfg = rack_of(&[("gain", Some(vec![-6.0206]))]);
    *shared.rack_mailbox.lock().unwrap() = Some(Box::new(RackProcessor::new(&cfg, 2, 48_000).unwrap()));
    shared.rack_new.store(true, Ordering::Release);
    let mut out = vec![0.0f32; 128];
    let mut rack = None;
    device_callback(&shared, &mut out, 2, 48_000.0, &mut rack);
    let expected = out.iter().copied().map(f32::abs).fold(0.0, f32::max);
    assert!((expected - 0.25).abs() < 1e-4);
    assert_eq!(shared.levels.take(), [expected, expected]);
    assert_eq!(shared.levels.take(), [0.0, 0.0]);
}

#[test]
fn a_mono_device_feeds_both_level_meters_from_its_one_channel() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.75; 64]] });
    let shared = shared_with(&state);
    play(&shared, &state, 0.0, 64.0);
    let mut out = vec![0.0f32; 64];
    let mut rack = None;
    device_callback(&shared, &mut out, 1, 48_000.0, &mut rack);
    let expected = out.iter().copied().map(f32::abs).fold(0.0, f32::max);
    assert!(expected > 0.5, "the mono output should carry the 0.75 file");
    assert_eq!(shared.levels.take(), [expected, expected]);
}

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
