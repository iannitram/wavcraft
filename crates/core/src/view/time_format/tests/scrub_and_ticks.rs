//! Tests for digit-group scrubbing, ruler tick steps, subdivisions, and clock formatting.

use super::*;

#[test]
fn digit_groups_scrub_by_their_unit() {
    let r = 48_000u32;
    // "1:02:03.500": h at 0, m at 2-3, s at 5-6, ms at 8-10.
    let t = "1:02:03.500";
    assert_eq!(TimeFormat::Decimal.unit_at(t, 0, r), Some(3600 * 48_000));
    assert_eq!(TimeFormat::Decimal.unit_at(t, 3, r), Some(60 * 48_000));
    assert_eq!(TimeFormat::Decimal.unit_at(t, 5, r), Some(48_000));
    assert_eq!(TimeFormat::Decimal.unit_at(t, 9, r), Some(48));
    assert_eq!(TimeFormat::Decimal.unit_at(t, 4, r), Some(48_000), "a separator belongs to the group on its right");
    assert_eq!(TimeFormat::Decimal.unit_at("1:02.5", 5, r), Some(4800), "one fraction digit is tenths");
    assert_eq!(TimeFormat::Decimal.unit_at("0:03", 3, r), Some(48_000), "no fraction: the last group is seconds");
    assert_eq!(TimeFormat::Compact.unit_at("0:03", 0, r), Some(60 * 48_000));
    assert_eq!(TimeFormat::Smpte30.unit_at("01:02:03:15", 10, r), Some(1600));
    assert_eq!(TimeFormat::Smpte30.unit_at("01:02:03:15", 7, r), Some(48_000));
    assert_eq!(TimeFormat::Smpte30.unit_at("01:02:03:15", 1, r), Some(3600 * 48_000));
    assert_eq!(TimeFormat::Smpte25.unit_at("01:02:03:15", 10, r), Some(1920), "one frame at 25 fps");
    assert_eq!(TimeFormat::Samples.unit_at("123456", 5, r), Some(1));
    assert_eq!(TimeFormat::Samples.unit_at("123456", 2, r), Some(1000));
    assert_eq!(TimeFormat::Decimal.unit_at("", 0, r), None);
    assert_eq!(TimeFormat::Decimal.unit_at(t, 0, 0), None);
    assert_eq!(TimeFormat::Decimal.unit_at(t, 99, r), Some(48), "past the end is the last group");
}

#[test]
fn bars_and_beats_scrub_at_the_tempo() {
    let r = 48_000u32;
    // "2:3.480": the bar at 0, the beat at 2, the tick group at 4 to 6.
    let t = Tempo::default(); // 120 bpm 4/4: a bar is 2 s, a beat 0.5 s, 960 ticks a beat
    assert_eq!(TimeFormat::BarsBeats.unit_at_with("2:3.480", 0, r, &t), Some(96_000), "bar");
    assert_eq!(TimeFormat::BarsBeats.unit_at_with("2:3.480", 2, r, &t), Some(24_000), "beat");
    assert_eq!(TimeFormat::BarsBeats.unit_at_with("2:3.480", 5, r, &t), Some(25), "tick: 24,000 / 960");
    let waltz = Tempo::new(60.0, 3, 4).unwrap(); // a bar is 3 s, a beat 1 s
    assert_eq!(TimeFormat::BarsBeats.unit_at_with("3:2.000", 0, r, &waltz), Some(144_000));
    assert_eq!(TimeFormat::BarsBeats.unit_at_with("3:2.000", 2, r, &waltz), Some(48_000));
}

#[test]
fn scrubbing_is_clamped_to_the_file() {
    assert_eq!(TimeFormat::scrub(100, 3, 10, 1000), 130);
    assert_eq!(TimeFormat::scrub(100, -50, 10, 1000), 0);
    assert_eq!(TimeFormat::scrub(990, 5, 10, 1000), 1000);
    assert_eq!(TimeFormat::scrub(5, i64::MIN, usize::MAX, 9), 0);
}

#[test]
fn tick_steps_follow_the_format() {
    assert_eq!(TimeFormat::Decimal.tick_step(0.7, 48_000), 1.0);
    assert!((TimeFormat::Samples.tick_step(0.0011, 48_000) - 100.0 / 48_000.0).abs() < 1e-12);
    assert!((TimeFormat::Smpte30.tick_step(0.02, 48_000) - 1.0 / 30.0).abs() < 1e-12);
    assert!((TimeFormat::Smpte30.tick_step(0.2, 48_000) - 10.0 / 30.0).abs() < 1e-12);
    assert_eq!(TimeFormat::Smpte30.tick_step(3.0, 48_000), 5.0);
    // Bars and Beats at 120 bpm 4/4 (a beat 0.5 s, a bar 2 s): sixty-fourths of a beat, then bars.
    let t = Tempo::default();
    assert!((TimeFormat::BarsBeats.tick_step_with(0.0001, 48_000, &t) - 0.5 / 64.0).abs() < 1e-12);
    assert_eq!(TimeFormat::BarsBeats.tick_step_with(3.0, 48_000, &t), 4.0);
    assert_eq!(TimeFormat::BarsBeats.subdivisions_with(2.0, 48_000, &t), 4, "one bar cuts into its four beats");
    assert_eq!(TimeFormat::Compact.tick_step(5000.0, 48_000), 3600.0);
    assert!((TimeFormat::Smpte24.tick_step(0.02, 48_000) - 1.0 / 24.0).abs() < 1e-12);
    assert!((TimeFormat::Smpte5994.tick_step(0.01, 48_000) - 1001.0 / 60_000.0).abs() < 1e-12);
}

#[test]
fn fine_ticks_cut_the_step_into_whole_units() {
    let r = 48_000;
    assert_eq!(TimeFormat::Decimal.subdivisions(1.0, r), 5);
    assert_eq!(TimeFormat::Decimal.subdivisions(0.002, r), 2);
    assert_eq!(TimeFormat::Decimal.subdivisions(0.5, r), 5);
    assert_eq!(TimeFormat::Decimal.subdivisions(30.0, r), 3);
    assert_eq!(TimeFormat::Decimal.subdivisions(60.0, r), 6);
    assert_eq!(TimeFormat::Samples.subdivisions(1.0 / 48_000.0, r), 1, "one sample cannot be cut");
    assert_eq!(TimeFormat::Samples.subdivisions(100.0 / 48_000.0, r), 5);
    assert_eq!(TimeFormat::Samples.subdivisions(20.0 / 48_000.0, r), 2);
    assert_eq!(TimeFormat::Smpte30.subdivisions(1.0 / 30.0, r), 1, "one frame cannot be cut");
    assert_eq!(TimeFormat::Smpte30.subdivisions(10.0 / 30.0, r), 5);
    assert_eq!(TimeFormat::Smpte30.subdivisions(15.0 / 30.0, r), 3);
    assert_eq!(TimeFormat::Smpte30.subdivisions(5.0, r), 5);
    // Every step the ruler can choose divides evenly in its own format.
    for fmt in TimeFormat::ALL {
        for k in 0..60 {
            let step = fmt.tick_step(f64::from(k) * 0.137 + 1e-4, r);
            assert!(fmt.subdivisions(step, r) >= 1, "{fmt:?} {step}");
        }
    }
}

#[test]
fn times_read_like_a_clock() {
    assert_eq!(format_time(0, 48_000), "0:00.000");
    assert_eq!(format_time(48_000 * 61 + 24_000, 48_000), "1:01.500");
    assert_eq!(format_time(HOUR + 48_000 * 125 + 48, 48_000), "1:02:05.001");
    assert_eq!(format_time(44_099, 44_100), "0:00.999");
    assert_eq!(format_time(5, 0), "0:00.000");
}
