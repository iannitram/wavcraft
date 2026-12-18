// A one-cut list is what these tests mean, not a range of ranges.
#![allow(clippy::single_range_in_vec_init)]

use std::ops::Range;

use super::*;

const RATE: u32 = 48_000;

fn tone(frames: usize, hz: f64, amp: impl Fn(usize) -> f64) -> Vec<f32> {
    (0..frames).map(|i| (amp(i) * (std::f64::consts::TAU * hz * i as f64 / f64::from(RATE)).sin()) as f32).collect()
}

fn is_crossing(mono: &[f32], i: u64) -> bool {
    let i = i as usize;
    mono[i] == 0.0 || (mono[i - 1] < 0.0) != (mono[i] < 0.0)
}

#[test]
fn reach_at_48k() {
    assert_eq!(Reach::at_rate(RATE), Reach { energy: 960, zero: 240, half: 48 });
    assert_eq!(Reach::at_rate(1000).half, 2);
}

#[test]
fn an_edge_in_speech_moves_into_the_nearby_gap() {
    // 200 Hz at 0.5, with 10 ms of silence starting 12 ms after the word edge at 10,000.
    let gap = 10_576..11_056;
    let mono = tone(20_000, 200.0, |i| if gap.contains(&(i as u64)) { 0.0 } else { 0.5 });
    let moved = quiet_edge(10_000, &mono, 0, &Reach::at_rate(RATE));
    assert!(gap.contains(&moved), "moved to {moved}");
    assert!(is_crossing(&mono, moved));
}

#[test]
fn the_quiet_point_lands_on_a_zero_crossing() {
    // 150 Hz whose level dips to 0.05 at frame 10,500, never to silence.
    let mono = tone(20_000, 150.0, |i| 0.05 + (i as f64 - 10_500.0).abs() / 20_000.0);
    let moved = quiet_edge(10_000, &mono, 0, &Reach::at_rate(RATE));
    assert!(moved.abs_diff(10_500) < 320, "moved to {moved}");
    assert!(is_crossing(&mono, moved));
}

#[test]
fn an_edge_in_silence_stays() {
    let mono = vec![0.0f32; 5_000];
    assert_eq!(quiet_edge(2_500, &mono, 0, &Reach::at_rate(RATE)), 2_500);
}

#[test]
fn a_gap_out_of_reach_is_not_reached() {
    let reach = Reach::at_rate(RATE);
    let gap = 12_000..12_480; // 40 ms after the edge
    let mono = tone(20_000, 200.0, |i| if gap.contains(&(i as u64)) { 0.0 } else { 0.5 });
    let moved = quiet_edge(10_000, &mono, 0, &reach);
    assert!(moved.abs_diff(10_000) <= reach.energy + reach.zero, "moved to {moved}");
    assert!(!gap.contains(&moved));
}

#[test]
fn the_window_offset_is_honoured() {
    let reach = Reach::at_rate(RATE);
    let gap = 10_576..11_056;
    let whole = tone(20_000, 200.0, |i| if gap.contains(&(i as u64)) { 0.0 } else { 0.5 });
    let frames = window(10_000, &reach, 20_000);
    let part = &whole[frames.start as usize..frames.end as usize];
    assert_eq!(quiet_edge(10_000, part, frames.start, &reach), quiet_edge(10_000, &whole, 0, &reach));
}

#[test]
fn a_window_too_short_leaves_the_edge() {
    let reach = Reach::at_rate(RATE);
    assert_eq!(quiet_edge(100, &[0.5, -0.5, 0.5], 99, &reach), 100);
    assert_eq!(quiet_edge(100, &[], 100, &reach), 100);
    assert_eq!(quiet_edge(50, &[0.0; 200], 99, &reach), 50);
}

#[test]
fn window_is_clamped_to_the_file() {
    let reach = Reach::at_rate(RATE);
    assert_eq!(window(100, &reach, 50_000), 0..100 + reach.span());
    assert_eq!(window(49_990, &reach, 50_000), 49_990 - reach.span()..50_000);
}

#[test]
fn ranges_keep_order_and_never_overlap() {
    // Silent gaps just after each word edge: 2,000, 6,000, 9,000 and 14,000.
    let gaps = [2_300..2_500, 6_300..6_500, 9_300..9_500, 14_300..14_500];
    let mono = tone(20_000, 200.0, |i| if gaps.iter().any(|g| g.contains(&(i as u64))) { 0.0 } else { 0.5 });
    let reach = Reach::at_rate(RATE);
    let read = |r: Range<u64>| Some(mono[r.start as usize..r.end as usize].to_vec());
    let out = quiet_ranges(&[2_000..6_000, 9_000..14_000], 20_000, &reach, read);
    assert_eq!(out.len(), 2);
    for (r, g) in out.iter().zip([[&gaps[0], &gaps[1]], [&gaps[2], &gaps[3]]]) {
        assert!(g[0].contains(&r.start) && g[1].contains(&r.end), "{r:?}");
    }
    assert!(out[0].end <= out[1].start);
}

#[test]
fn a_cut_that_would_invert_keeps_its_edges() {
    // A 100-frame cut in speech with one short gap after it: both edges would move to it.
    let mono = tone(20_000, 200.0, |i| if (10_300..10_400).contains(&i) { 0.0 } else { 0.5 });
    let reach = Reach::at_rate(RATE);
    let read = |r: Range<u64>| Some(mono[r.start as usize..r.end as usize].to_vec());
    let out = quiet_ranges(&[10_000..10_100], 20_000, &reach, read);
    assert_eq!(out, vec![10_000..10_100]);
}

#[test]
fn edges_at_the_file_bounds_stay() {
    // Speech with a short gap 7 ms in from each end: a cut from the start or to the end
    // must not leave a sliver of the deleted word before the gap.
    let len = 20_000;
    let mono = tone(20_000, 200.0, |i| if (300..492).contains(&i) || (19_500..19_700).contains(&i) { 0.0 } else { 0.5 });
    let reach = Reach::at_rate(RATE);
    let read = |r: Range<u64>| Some(mono[r.start as usize..r.end as usize].to_vec());
    assert_eq!(quiet_ranges(&[0..len], len, &reach, read)[0], 0..len);
    assert_eq!(quiet_ranges(&[0..5_000], len, &reach, read)[0].start, 0);
    assert_eq!(quiet_ranges(&[10_000..len], len, &reach, read)[0].end, len);
}

#[test]
fn an_unreadable_window_keeps_the_edge() {
    let out = quiet_ranges(&[1_000..2_000], 20_000, &Reach::at_rate(RATE), |_| None);
    assert_eq!(out, vec![1_000..2_000]);
}

#[test]
fn zero_reach_preserves_exact_ranges() {
    let mut reads = 0usize;
    let out = quiet_ranges(&[100..250, 400..900], 1_000, &Reach::zero(), |_| {
        reads += 1;
        None
    });
    assert_eq!(out, vec![100..250, 400..900]);
    assert_eq!(reads, 0);
}
