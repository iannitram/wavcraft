use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use wavcraft_core::chanmap::ChannelMap;
use wavcraft_core::doc::span::EditSpan;
use wavcraft_core::rack::{RackConfig, RackProcessor};
use wavcraft_core::resample::Quality;
use wavcraft_core::transport::Plan;
use wavcraft_core::{AudioBuffer, DocState, Document};

use super::callback::{park_rack, render, run_rack, take_rack, take_rack_reset};
use super::devices::{SINK_BUFFER, SINK_CHANNELS, Sink};
use super::read_ahead::{begin, fill_all};
use super::state::{Command, Playback, RING_CHANNELS, Shared};
use super::{Metronome, OutputChoice, Player};

/// Poll `ready` until it holds, failing after `timeout`.
fn wait_until(what: &str, timeout: Duration, mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < timeout, "timed out after {timeout:?} waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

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
fn reopening_parks_the_stored_rack_for_each_new_device_rate() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0; 8]] });
    let shared = shared_with(&state);
    let active = rack_of(&[("invert", None)]);

    for rate in [44_100, 96_000] {
        shared.rack_new.store(false, Ordering::Release);
        park_rack(&shared, &active, 2, rate).unwrap();
        assert!(shared.rack_new.load(Ordering::Acquire));
        let slot = shared.rack_mailbox.lock().unwrap();
        let rack = slot.as_ref().expect("active rack is parked");
        assert_eq!(rack.channels(), 2);
        assert_eq!(rack.rate(), rate);
    }

    let inactive = RackConfig::new();
    park_rack(&shared, &inactive, 2, 96_000).unwrap();
    assert!(shared.rack_new.load(Ordering::Acquire));
    assert!(shared.rack_mailbox.lock().unwrap().is_none());
}

#[test]
fn a_rejected_rack_is_not_stored_for_the_next_reopen() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0; 8]] });
    let (commands, _inbox) = channel();
    let mut player = Player {
        shared: Arc::new(shared_with(&state)),
        commands,
        stream: None,
        sink: None,
        error: None,
        device: String::new(),
        host: String::new(),
        buffer: None,
        buffer_range: None,
        wanted: OutputChoice::default(),
        out_channels: 2,
        out_rate: 48_000,
        rack_config: Mutex::new(None),
        held: Mutex::new(None),
        wraps_base: AtomicU32::new(0),
        reopens: AtomicU32::new(0),
        metronome: Mutex::new(Metronome::default()),
    };
    let good = rack_of(&[("invert", None)]);
    player.set_rack(&good).unwrap();
    assert_eq!(*player.rack_config.lock().unwrap(), Some(good.clone()));

    // A device with no channels: the rack is refused, so the stored settings stay the last
    // good ones instead of the refused one.
    player.out_channels = 0;
    let refused = rack_of(&[("invert", None), ("invert", None)]);
    assert_ne!(refused, good);
    assert!(player.set_rack(&refused).is_err());
    assert_eq!(*player.rack_config.lock().unwrap(), Some(good.clone()), "the refused settings are not stored");

    // With no good settings yet, a refused rack stores nothing at all.
    player.rack_config = Mutex::new(None);
    assert!(player.set_rack(&refused).is_err());
    assert!(player.rack_config.lock().unwrap().is_none());
}

#[test]
fn a_start_sets_the_rack_reset_flag_and_the_callback_consumes_it_once() {
    let shared = Shared::new();
    assert!(!shared.rack_reset.load(Ordering::Acquire));
    shared.start(0.0, 1000.0);
    assert!(shared.rack_reset.load(Ordering::Acquire), "start asks for a rack reset");
    let mut rack = None;
    assert!(take_rack_reset(&shared, &mut rack));
    assert!(!shared.rack_reset.load(Ordering::Acquire), "the callback consumed the flag");
    assert!(!take_rack_reset(&shared, &mut rack), "it is consumed only once");
    // A seek or restart goes through start_with too.
    shared.start_with(500.0, 1000.0, || {});
    assert!(shared.rack_reset.load(Ordering::Acquire));
    assert!(take_rack_reset(&shared, &mut rack));
    assert!(!take_rack_reset(&shared, &mut rack));
}

#[test]
fn a_rack_parked_in_the_mailbox_processes_what_plays() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.5; 5000], vec![-0.25; 5000]] });
    let shared = shared_with(&state);
    let mut local = None;
    // Nothing parked: the callback keeps no rack.
    take_rack(&shared, &mut local);
    assert!(local.is_none());
    // Park Invert + Gain -6.0206 dB (two slots), as Player::set_rack does.
    let cfg = rack_of(&[("invert", None), ("gain", Some(vec![-6.0206]))]);
    *shared.rack_mailbox.lock().unwrap() = Some(Box::new(RackProcessor::new(&cfg, 2, 48_000).unwrap()));
    shared.rack_new.store(true, Ordering::Release);
    // A busy mailbox is skipped, not waited for.
    {
        let _held = shared.rack_mailbox.lock().unwrap();
        take_rack(&shared, &mut local);
        assert!(local.is_none() && shared.rack_new.load(Ordering::Acquire));
    }
    take_rack(&shared, &mut local);
    assert!(local.is_some() && !shared.rack_new.load(Ordering::Acquire));
    // 3000 frames: more than one rack chunk.
    play(&shared, &state, 0.0, 5000.0);
    let mut out = vec![0.0f32; 6000];
    render(&shared, &mut out, 2, 48_000.0);
    run_rack(local.as_mut().unwrap(), &mut out, 2);
    for f in [0usize, 1, 1023, 1024, 2999] {
        assert!((out[2 * f] + 0.25).abs() < 1e-4 && (out[2 * f + 1] - 0.125).abs() < 1e-4, "frame {f}: {} {}", out[2 * f], out[2 * f + 1]);
    }
    // Swapping in "no rack" leaves the old one in the mailbox for the UI to drop.
    shared.rack_new.store(true, Ordering::Release);
    take_rack(&shared, &mut local);
    assert!(local.is_none() && shared.rack_mailbox.lock().unwrap().is_some());
}

#[test]
fn the_rack_runs_on_integer_output_and_leaves_extra_channels_alone() {
    let cfg = rack_of(&[("invert", None)]);
    let mut rack = RackProcessor::new(&cfg, 2, 48_000).unwrap();
    let mut out = vec![0i16; 4 * 3];
    for f in 0..3 {
        out[4 * f] = 8192;
        out[4 * f + 1] = -16384;
        out[4 * f + 2] = 1234;
    }
    run_rack(&mut rack, &mut out, 4);
    for f in 0..3 {
        assert!((i32::from(out[4 * f]) + 8192).abs() <= 1 && (i32::from(out[4 * f + 1]) - 16384).abs() <= 1, "{out:?}");
        assert_eq!((out[4 * f + 2], out[4 * f + 3]), (1234, 0), "channels 3 and 4 are not the rack's");
    }
}

/// Start `plan` the way `Player::start` / `Player::grain` and the read-ahead thread do.
fn play_plan(shared: &Shared, state: &DocState, plan: &Plan, from: f64, rev: bool, speed: f64, grain: bool) {
    let generation = shared.start_plan(*plan, from, rev, speed, grain);
    let feed = begin(shared, state, generation);
    fill_all(shared, &feed);
}

fn ramp_state(rate: u32, n: usize) -> DocState {
    doc_of(AudioBuffer { sample_rate: rate, channels: vec![(0..n).map(|i| i as f32).collect()] })
}

fn left(out: &[f32]) -> Vec<f32> {
    out.chunks(2).map(|f| f[0]).collect()
}

#[test]
fn a_loop_goes_round_through_the_ring() {
    let state = ramp_state(48_000, 100);
    let shared = shared_with(&state);
    play_plan(&shared, &state, &Plan { looping: true, ..Plan::new(10.0, 14.0) }, 12.0, false, 1.0, false);
    let mut out = vec![0.0f32; 2 * 10];
    render(&shared, &mut out, 2, 48_000.0);
    assert_eq!(left(&out), [12.0, 13.0, 10.0, 11.0, 12.0, 13.0, 10.0, 11.0, 12.0, 13.0]);
    assert!(playback(&shared).playing, "a loop does not stop");
    assert_eq!(playback(&shared).wraps(), 3, "two wraps inside the buffer and one at its end");
    assert_eq!(playback(&shared).file_position(), 10.0);
}

#[test]
fn the_skipped_part_is_not_heard() {
    let state = ramp_state(48_000, 100);
    let shared = shared_with(&state);
    let plan = Plan { skip_start: 5.0, skip_end: 8.0, ..Plan::new(2.0, 11.0) };
    play_plan(&shared, &state, &plan, 2.0, false, 1.0, false);
    let mut out = vec![0.0f32; 2 * 10];
    render(&shared, &mut out, 2, 48_000.0);
    assert_eq!(left(&out), [2.0, 3.0, 4.0, 8.0, 9.0, 10.0, 0.0, 0.0, 0.0, 0.0]);
    assert!(!playback(&shared).playing);
}

#[test]
fn backward_playback_reads_the_file_in_reverse() {
    let state = ramp_state(48_000, 100);
    let shared = shared_with(&state);
    play_plan(&shared, &state, &Plan::new(10.0, 20.0), 19.0, true, 1.0, false);
    let mut out = vec![0.0f32; 2 * 14];
    render(&shared, &mut out, 2, 48_000.0);
    let l = left(&out);
    assert_eq!(&l[..10], [19.0, 18.0, 17.0, 16.0, 15.0, 14.0, 13.0, 12.0, 11.0, 10.0]);
    assert!(l[10..].iter().all(|v| *v == 0.0), "then silence at the start");
    assert!(!playback(&shared).playing, "stopped at the start");
    assert_eq!(playback(&shared).file_position(), 10.0);
}

#[test]
fn a_backward_loop_wraps_to_the_end() {
    let state = ramp_state(48_000, 100);
    let shared = shared_with(&state);
    play_plan(&shared, &state, &Plan { looping: true, ..Plan::new(10.0, 14.0) }, 11.0, true, 1.0, false);
    let mut out = vec![0.0f32; 2 * 6];
    render(&shared, &mut out, 2, 48_000.0);
    assert_eq!(left(&out), [11.0, 10.0, 13.0, 12.0, 11.0, 10.0]);
    assert!(playback(&shared).playing);
}

#[test]
fn double_speed_skips_every_other_frame_and_a_half_speed_interpolates() {
    let state = ramp_state(48_000, 100);
    let shared = shared_with(&state);
    play_plan(&shared, &state, &Plan::new(0.0, 100.0), 0.0, false, 2.0, false);
    let mut out = vec![0.0f32; 2 * 4];
    render(&shared, &mut out, 2, 48_000.0);
    assert_eq!(left(&out), [0.0, 2.0, 4.0, 6.0]);
    play_plan(&shared, &state, &Plan::new(0.0, 100.0), 0.0, false, 0.5, false);
    render(&shared, &mut out, 2, 48_000.0);
    assert_eq!(left(&out), [0.0, 0.5, 1.0, 1.5]);
}

#[test]
fn a_grain_fades_in_and_out() {
    let state = doc_of(AudioBuffer { sample_rate: 1000, channels: vec![vec![1.0; 2000]] });
    let shared = shared_with(&state);
    play_plan(&shared, &state, &Plan::new(100.0, 400.0), 100.0, false, 1.0, true);
    let mut out = vec![0.0f32; 2 * 300];
    render(&shared, &mut out, 2, 1000.0);
    let l = left(&out);
    assert_eq!(l[0], 0.0, "starts silent");
    assert!(l[3] > 0.0 && l[3] < 1.0, "fading in: {}", l[3]);
    assert_eq!(l[150], 1.0);
    assert!(l[298] < 1.0, "fading out");
}

/// An edit made during playback (f48): the play goes on from the same place in the music, moved
/// across the edit, and the play's end moves with it.
#[test]
fn an_edit_while_playing_keeps_the_place_in_the_music() {
    let mut p = Player::new(OutputChoice::default(), ChannelMap::default(), Quality::default());
    p.stream = None;
    let sink = Sink::start(&p.shared);
    p.out_rate = sink.rate;
    p.out_channels = SINK_CHANNELS;
    p.shared.device_rate.store(sink.rate, Ordering::Release);
    p.sink = Some(sink);
    let _ = p.commands.send(Command::Rebuild);
    p.set_audio(Some(ramp_state(48_000, 480_000)));
    assert!(p.start(&Plan::new(0.0, 480_000.0), 100_000.0));
    std::thread::sleep(Duration::from_millis(60));
    let before = p.position() as f64;
    // The wall-clock time between the two reads: a busy runner can sleep far longer than 60 ms.
    let t0 = std::time::Instant::now();
    // Cut the first 50,000 frames, all of them before the playhead: the same music, 50,000 frames earlier.
    let generation = p.shared.snapshot().generation;
    p.replace_audio(Some(ramp_state(48_000, 430_000)), &EditSpan { at: 0, removed: 50_000, inserted: 0 });
    let now = p.shared.snapshot();
    assert!(now.generation > generation, "the restart takes a new generation");
    assert!((now.end - 430_000.0).abs() < 1.0, "the end moved with the cut: {}", now.end);
    assert!(p.is_playing(), "the play goes on");
    std::thread::sleep(Duration::from_millis(60));
    let after = p.position() as f64;
    let elapsed = t0.elapsed().as_secs_f64() * f64::from(p.out_rate);
    let expect = before - 50_000.0;
    // The play carries on from the mapped place, and has moved forward by no more than the time that passed.
    assert!(after >= expect - 2_000.0, "carries on from the mapped place: after {after}, expect {expect}, elapsed {elapsed}");
    assert!(after <= expect + elapsed + 2_000.0, "has not run ahead of the real time: after {after}, expect {expect}, elapsed {elapsed}");
    p.stop();
}

/// Pause keeps the place; resume carries on from it (the silent test sink moves the position).
#[test]
fn pause_keeps_the_place_and_resume_carries_on() {
    let mut p = Player::new(OutputChoice::default(), ChannelMap::default(), Quality::default());
    // The silent sink stands in for the device (what `WAVCRAFT_NO_AUDIO=1` does at start-up).
    p.stream = None;
    let sink = Sink::start(&p.shared);
    p.out_rate = sink.rate;
    p.out_channels = SINK_CHANNELS;
    p.shared.device_rate.store(sink.rate, Ordering::Release);
    p.sink = Some(sink);
    let _ = p.commands.send(Command::Rebuild);
    assert!(p.has_output());
    p.set_audio(Some(ramp_state(48_000, 480_000)));
    assert!(p.start(&Plan::new(0.0, 480_000.0), 1000.0));
    wait_until("the sink to move the position", Duration::from_secs(20), || p.position() > 1000);
    let moved = p.position();
    assert!(p.is_playing() && moved > 1000, "the sink moves it: {moved}");
    p.pause();
    let held = p.position();
    assert!(!p.is_playing() && held >= moved);
    let _ = p.take_energy();
    let mut idle_frames = 0;
    wait_until("the sink to go idle", Duration::from_secs(20), || {
        idle_frames += p.take_energy()[0].1;
        idle_frames >= 2 * SINK_BUFFER as u64
    });
    assert_eq!(p.position(), held, "paused: still");
    assert!(p.resume());
    wait_until("the sink to carry on", Duration::from_secs(20), || p.position() > held);
    assert!(p.position() > held, "resumed from the same place");
    p.stop();
    assert!(!p.is_playing());
    assert!(!p.resume(), "nothing to resume after a stop");
}
