//! Unit tests for metronome click timing and synthesized click waveforms.

use super::*;

/// Builds a [`ClickTrack`] for `bpm`, time signature `n`/`d`, and sample `rate`.
fn track(bpm: f64, n: u32, d: u32, rate: u32) -> ClickTrack {
    ClickTrack::new(Tempo::new(bpm, n, d).unwrap(), rate)
}

/// Extracts the start frame of each [`Click`] in `c`.
fn frames(c: &[Click]) -> Vec<u64> {
    c.iter().map(|c| c.frame).collect()
}

#[test]
fn four_four_at_120_clicks_every_half_second_with_the_accent_on_bar_1() {
    let c = track(120.0, 4, 4, 44_100).clicks_between(0.0, 4.0);
    assert_eq!(frames(&c), (0..8).map(|k| k * 22_050).collect::<Vec<_>>());
    let accents: Vec<bool> = c.iter().map(|c| c.accent).collect();
    assert_eq!(accents, [true, false, false, false, true, false, false, false]);
    let c = track(120.0, 4, 4, 48_000).clicks_between(0.0, 4.0);
    assert_eq!(frames(&c), (0..8).map(|k| k * 24_000).collect::<Vec<_>>());
}

#[test]
fn three_four_at_90_clicks_every_two_thirds_of_a_second() {
    let c = track(90.0, 3, 4, 44_100).clicks_between(0.0, 4.0);
    assert_eq!(frames(&c), [0, 29_400, 58_800, 88_200, 117_600, 147_000]);
    assert_eq!(c.iter().filter(|c| c.accent).map(|c| c.beat).collect::<Vec<_>>(), [0, 3]);
    let c = track(90.0, 3, 4, 48_000).clicks_between(0.0, 4.0);
    assert_eq!(frames(&c), [0, 32_000, 64_000, 96_000, 128_000, 160_000]);
}

#[test]
fn a_window_in_the_middle_gets_the_beats_inside_and_the_end_is_exclusive() {
    let t = track(120.0, 4, 4, 44_100);
    // [0.5 s, 2.0 s): beats at 0.5, 1.0, 1.5; the beat at exactly 2.0 s is out.
    let c = t.clicks_between(0.5, 2.0);
    assert_eq!(frames(&c), [22_050, 44_100, 66_150]);
    assert_eq!(c[0].beat, 1);
    // Just after a beat: the next one is first.
    assert_eq!(frames(&t.clicks(22_051, 44_101)), [44_100]);
    assert!(t.clicks(5, 5).is_empty());
}

#[test]
fn six_eight_beats_are_eighth_notes() {
    // 6/8 at 120: a beat (an eighth) is 0.25 s, a bar 1.5 s with the accent every sixth beat.
    let c = track(120.0, 6, 8, 48_000).clicks_between(0.0, 1.5);
    assert_eq!(c.len(), 6);
    assert_eq!(c[1].frame, 12_000);
    assert!(c[0].accent && c[1..].iter().all(|c| !c.accent));
    assert_eq!(track(120.0, 6, 8, 48_000).bars_frames(1), 72_000);
}

#[test]
fn a_count_in_of_n_bars_is_n_times_the_bar() {
    assert_eq!(track(120.0, 4, 4, 44_100).bars_frames(2), 176_400);
    assert_eq!(track(90.0, 3, 4, 48_000).bars_frames(1), 96_000);
    assert_eq!(track(90.0, 3, 4, 48_000).bars_frames(0), 0);
}

#[test]
fn the_click_sounds_are_short_distinct_and_start_off_zero() {
    for rate in [44_100, 48_000] {
        let (a, n) = (click_sound(rate, true), click_sound(rate, false));
        assert!(a[0] != 0.0 && n[0] != 0.0);
        assert!(a.len() > n.len() && a.len() < rate as usize / 10);
        assert!(a != n);
        assert!(a.iter().chain(&n).all(|v| v.abs() <= 0.8));
        assert!(a.iter().map(|v| v.abs()).fold(0.0, f32::max) > 0.3);
    }
}
