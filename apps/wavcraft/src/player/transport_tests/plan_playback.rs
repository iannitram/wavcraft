//! Plan-based playback tests: looping, skipping, reverse, speed scaling, and grains.

use super::*;

/// Start `plan` the way `Player::start` / `Player::grain` and the read-ahead thread do.
fn play_plan(shared: &Shared, state: &DocState, plan: &Plan, from: f64, rev: bool, speed: f64, grain: bool) {
    let generation = shared.start_plan(*plan, from, rev, speed, grain);
    let feed = begin(shared, state, generation);
    fill_all(shared, &feed);
}

/// Extract the left channel from interleaved stereo frames.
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
