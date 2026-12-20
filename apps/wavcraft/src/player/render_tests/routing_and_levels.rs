//! Tests for channel-map routing and post-rack output peak level metering.

use std::sync::atomic::Ordering;

use wavcraft_core::AudioBuffer;
use wavcraft_core::chanmap::ChannelMap;
use wavcraft_core::rack::RackProcessor;

use super::super::callback::{device_callback, render};
use super::super::state::Shared;
use super::{doc_of, play, rack_of, shared_with};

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
