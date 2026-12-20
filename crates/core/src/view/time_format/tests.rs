use super::*;
use crate::tempo::Tempo;

const HOUR: usize = 48_000 * 3600;

#[test]
fn formats_read_as_documented() {
    let r = 48_000;
    let at = 3723 * r + r / 2; // 1:02:03.500
    assert_eq!(TimeFormat::Decimal.format(at, r as u32), "1:02:03.500");
    assert_eq!(TimeFormat::Compact.format(at, r as u32), "1:02:03.5");
    assert_eq!(TimeFormat::Compact.format(3 * r, r as u32), "0:03");
    assert_eq!(TimeFormat::Compact.format(0, r as u32), "0:00");
    assert_eq!(TimeFormat::Compact.format(62 * r, r as u32), "1:02");
    assert_eq!(TimeFormat::Samples.format(at, r as u32), at.to_string());
    assert_eq!(TimeFormat::Smpte30.format(at, r as u32), "01:02:03:15");
    assert_eq!(TimeFormat::Smpte30.format(0, 0), "00:00:00:00");
    assert_eq!(TimeFormat::Smpte30.format(r - 1, r as u32), "00:00:00:29");
}

#[test]
fn what_is_formatted_parses_back_to_the_same_text() {
    for rate in [8000u32, 22_050, 44_100, 48_000, 96_000] {
        for frame in [0usize, 1, 7, 441, 999, 1000, 4410, rate as usize - 1, rate as usize, 12_345_678, 3600 * rate as usize + 17] {
            for fmt in TimeFormat::ALL {
                let text = fmt.format(frame, rate);
                let back = fmt.parse(&text, rate).unwrap_or_else(|| panic!("{fmt:?} {text:?} did not parse"));
                assert_eq!(fmt.format(back, rate), text, "{fmt:?} at {rate} Hz, frame {frame}");
                assert!(back <= frame, "{fmt:?}: the parsed frame is the first with that text");
                if fmt == TimeFormat::Samples {
                    assert_eq!(back, frame);
                }
            }
        }
    }
}

#[test]
fn typed_times_in_each_format() {
    let r = 48_000;
    assert_eq!(TimeFormat::Decimal.parse("1:02.5", r), Some(62 * 48_000 + 24_000));
    assert_eq!(TimeFormat::Decimal.parse("12.25", r), Some(12 * 48_000 + 12_000));
    assert_eq!(TimeFormat::Decimal.parse("90", r), Some(90 * 48_000));
    assert_eq!(TimeFormat::Compact.parse("1:00:00", r), Some(HOUR));
    assert_eq!(TimeFormat::Samples.parse("1,000", r), Some(1000));
    assert_eq!(TimeFormat::Smpte30.parse("00:00:01:15", r), Some(48_000 + 24_000));
    assert_eq!(TimeFormat::Smpte30.parse("1:15", r), Some(48_000 + 24_000));
    assert_eq!(TimeFormat::Smpte30.parse("00:00:01;15", r), Some(72_000));
    for bad in ["", "abc", "1:2:3:4:5", "1:75.0", "-3", "1.", ".5x", "1::2"] {
        assert_eq!(TimeFormat::Decimal.parse(bad, r), None, "{bad:?}");
    }
    assert_eq!(TimeFormat::Smpte30.parse("00:00:01:30", r), None, "frame 30 does not exist at 30 fps");
    assert_eq!(TimeFormat::Smpte30.parse("5", r), None);
    assert_eq!(TimeFormat::Samples.parse("1.5", r), None);
    assert_eq!(TimeFormat::Decimal.parse("1", 0), None);
}

#[test]
fn ticks_are_exact_in_each_format() {
    assert_eq!(TimeFormat::Decimal.format_tick(3723.5, 44_100), "1:02:03.500");
    assert_eq!(TimeFormat::Compact.format_tick(0.5, 44_100), "0:00.5");
    assert_eq!(TimeFormat::Samples.format_tick(0.5, 44_100), "22050");
    assert_eq!(TimeFormat::Smpte30.format_tick(1.0 / 3.0, 44_100), "00:00:00:10");
    assert_eq!(TimeFormat::Smpte30.format_tick(2.0, 44_100), "00:00:02:00");
}

#[test]
fn the_smpte_formats_read_and_snap() {
    let r = 48_000;
    assert_eq!(TimeFormat::Smpte2997Df.format(1800 * 1001 * 48 / 30, r), "00:01:00;02");
    assert_eq!(TimeFormat::Smpte2997Df.parse("00:00:59;29", r).map(|f| TimeFormat::Smpte2997Df.format(f, r)), Some("00:00:59;29".into()));
    assert_eq!(TimeFormat::Smpte25.snap_to_frame(2900, r, 1_000_000), 3840);
    assert_eq!(TimeFormat::Decimal.snap_to_frame(2900, r, 1_000_000), 2900, "only SMPTE has frames");
    assert_eq!(TimeFormat::from_name("smpte30"), Some(TimeFormat::Smpte30), "the old settings spelling");
}

#[test]
fn custom_and_cd_formats_read_snap_and_name_themselves() {
    let r = 44_100;
    let c = TimeFormat::Custom(1000);
    assert_eq!(c.format(r as usize, r), "00:00:01:000");
    assert_eq!(c.parse("00:00:00:999", r).map(|f| c.format(f, r)), Some("00:00:00:999".into()));
    assert_eq!(c.parse("00:00:00:1000", r), None);
    let two = TimeFormat::Custom(2);
    assert_eq!(two.parse("00:00:01:01", r), Some(r as usize * 3 / 2));
    assert_eq!(two.parse("00:00:00:02", r), None);
    assert_eq!(TimeFormat::Cd75.format(588 * 75 * 61 + 5, r), "01:01:00");
    assert_eq!(TimeFormat::Cd75.format_tick(61.0, r), "01:01:00");
    assert_eq!(TimeFormat::Cd75.snap_to_frame(300, r, 10_000), 588);
    assert_eq!(TimeFormat::Custom(75).snap_to_frame(300, r, 10_000), 588, "75 fps custom is the CD grid");
    assert_eq!(TimeFormat::from_name("custom"), Some(TimeFormat::Custom(48)));
    assert_eq!(TimeFormat::from_name("cd75"), Some(TimeFormat::Cd75));
    assert_eq!(TimeFormat::Custom(30).menu_with_rate(), "Custom frame rate (30 fps)…");
}

#[test]
fn format_names_round_trip() {
    for f in TimeFormat::ALL {
        assert_eq!(TimeFormat::from_name(f.name()), Some(f));
    }
    assert_eq!(TimeFormat::from_name("nope"), None);
}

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
