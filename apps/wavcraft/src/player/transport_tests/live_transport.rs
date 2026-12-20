//! Live transport tests for edits during playback and pause/resume continuity.

use super::*;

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
