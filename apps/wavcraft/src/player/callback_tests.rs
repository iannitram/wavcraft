use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use wavcraft_core::rack::{RackConfig, RackProcessor};
use wavcraft_core::transport::Plan;
use wavcraft_core::{AudioBuffer, DocState, Document};

use super::callback::{record_output_levels, render, render_with, run_rack};
use super::devices::pick;
use super::read_ahead::{begin, fill_all};
use super::state::{Playback, RING_CHANNELS, Shared};
use super::{Held, Metronome, OutputChoice, Player};

/// How long a test thread waits for the render's hook before the test fails instead of hanging.
const HANDSHAKE_WAIT: Duration = Duration::from_secs(10);

/// How long the render's hook, holding the state lock, gives a racing call the chance to finish.
/// With the lock held the call cannot finish, so this wait always runs out; if the render ever
/// drops the lock between check and commit, the call finishes well inside it and the test fails.
const RACE_WINDOW: Duration = Duration::from_millis(200);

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

#[test]
fn restart_between_check_and_commit_is_not_clobbered() {
    let ramp: Vec<f32> = (0..1000).map(|i| i as f32).collect();
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![ramp] });
    let shared = shared_with(&state);
    play(&shared, &state, 0.0, 1000.0);
    let mut out = vec![0.0f32; 64];
    let (reached, hook_reached) = mpsc::channel::<()>();
    let (starting, about_to_start) = mpsc::channel::<()>();
    let (started, start_done) = mpsc::channel::<()>();
    std::thread::scope(|scope| {
        let live = &shared;
        let restart = scope.spawn(move || {
            hook_reached.recv_timeout(HANDSHAKE_WAIT).expect("render_with never reached its after_check hook");
            let _ = starting.send(());
            live.start(500.0, 1000.0);
            let _ = started.send(());
        });
        render_with(
            &shared,
            &mut out,
            1,
            48_000.0,
            || {},
            move || {
                // Hold the render between check and commit until the restart is under way.
                let _ = reached.send(());
                about_to_start.recv_timeout(HANDSHAKE_WAIT).expect("the restart thread never got to start()");
                let _ = start_done.recv_timeout(RACE_WINDOW);
            },
        );
        restart.join().unwrap();
    });
    assert_eq!(playback(&shared).pos, 500.0);
    assert!(playback(&shared).playing);
}

#[test]
fn restart_between_check_and_commit_is_not_clobbered_at_end_of_range() {
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0f32; 1000]] });
    let shared = shared_with(&state);
    play(&shared, &state, 10.0, 20.0);
    let mut out = vec![0.0f32; 64];
    let (reached, hook_reached) = mpsc::channel::<()>();
    let (starting, about_to_start) = mpsc::channel::<()>();
    let (started, start_done) = mpsc::channel::<()>();
    std::thread::scope(|scope| {
        let live = &shared;
        let restart = scope.spawn(move || {
            hook_reached.recv_timeout(HANDSHAKE_WAIT).expect("render_with never reached its after_check hook");
            let _ = starting.send(());
            live.start(500.0, 1000.0);
            let _ = started.send(());
        });
        render_with(
            &shared,
            &mut out,
            1,
            48_000.0,
            || {},
            move || {
                // Hold the render between check and commit until the restart is under way.
                let _ = reached.send(());
                about_to_start.recv_timeout(HANDSHAKE_WAIT).expect("the restart thread never got to start()");
                let _ = start_done.recv_timeout(RACE_WINDOW);
            },
        );
        restart.join().unwrap();
    });
    assert!(playback(&shared).playing);
    assert_eq!(playback(&shared).pos, 500.0);
}

#[test]
fn stop_during_render_is_safe() {
    let ramp: Vec<f32> = (0..1000).map(|i| i as f32).collect();
    let state = doc_of(AudioBuffer { sample_rate: 48_000, channels: vec![ramp] });
    // A player with no output and no threads: `Player::new` would open the sound card and start
    // the device watcher, which this test does not need.
    let (commands, _inbox) = channel();
    let player = Player {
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
        held: Mutex::new(Some(Held { plan: Plan::new(0.0, 1000.0), pos: 0.0, rev: false, speed: 1.0, grain: false })),
        wraps_base: AtomicU32::new(0),
        reopens: AtomicU32::new(0),
        metronome: Mutex::new(Metronome::default()),
    };
    let shared = &*player.shared;
    play(shared, &state, 0.0, 1000.0);
    let mut out = vec![0.0f32; 64];
    let (reached, hook_reached) = mpsc::channel::<()>();
    let (stopping, about_to_stop) = mpsc::channel::<()>();
    // The render runs on its own thread (the output stream makes `Player` itself unsendable on
    // macOS) and stop() is called from here, once the render sits between check and commit.
    std::thread::scope(|scope| {
        let render_thread = scope.spawn(move || {
            render_with(
                shared,
                &mut out,
                1,
                48_000.0,
                || {},
                move || {
                    // Hold the render between check and commit until stop() is under way.
                    let _ = reached.send(());
                    about_to_stop.recv_timeout(HANDSHAKE_WAIT).expect("the test thread never got to stop()");
                },
            );
        });
        let hooked = hook_reached.recv_timeout(HANDSHAKE_WAIT);
        if hooked.is_ok() {
            let _ = stopping.send(());
            player.stop();
        }
        render_thread.join().unwrap();
        hooked.expect("render_with never reached its after_check hook");
    });
    assert!(!playback(shared).playing);
    assert!(!player.is_playing());
    assert!(player.held.lock().unwrap_or_else(|e| e.into_inner()).is_none());
    let mut again = vec![0.0f32; 64];
    render(shared, &mut again, 1, 48_000.0);
}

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
