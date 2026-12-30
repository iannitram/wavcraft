//! Unit tests for SMPTE snapping, custom frame rates, and 75 fps CD timecode.

use super::super::*;
use super::R;

#[test]
fn snapping_goes_to_the_nearest_frame_boundary() {
    let f25 = SmpteRate::Fps25; // 1,920 samples a frame at 48 kHz
    assert_eq!(f25.snap(0, R, 10 * 48_000), 0);
    assert_eq!(f25.snap(959, R, 10 * 48_000), 0);
    assert_eq!(f25.snap(960, R, 10 * 48_000), 1920, "a tie goes later");
    assert_eq!(f25.snap(1920, R, 10 * 48_000), 1920);
    assert_eq!(f25.snap(1921 + 800, R, 10 * 48_000), 1920);
    assert_eq!(f25.snap(479_999, R, 480_000), 480_000);
    assert_eq!(f25.snap(479_999, R, 479_990), 479_990, "never past the end");
    // At 29.97 the boundaries are not whole numbers of samples; the snap lands on a first sample.
    let ndf = SmpteRate::Fps2997Ndf;
    for s in [1usize, 777, 5000, 48_000, 1_234_567] {
        let snapped = ndf.snap(s, R, usize::MAX);
        let n = ndf.frame_number(snapped, R);
        assert_eq!(snapped as u64, ndf.first_sample(n, R), "{s} -> {snapped}");
        assert!(snapped.abs_diff(s) <= 800, "within half a frame (800.8 samples)");
        assert_eq!(ndf.snap(snapped, R, usize::MAX), snapped, "snapping twice changes nothing");
    }
    assert_eq!(f25.snap(777, 0, 100), 777, "no rate: nothing to snap to");
}

#[test]
fn custom_rates_are_limited_to_2_through_1000() {
    assert_eq!(SmpteRate::custom(1), None);
    assert_eq!(SmpteRate::custom(0), None);
    assert_eq!(SmpteRate::custom(1001), None);
    assert_eq!(SmpteRate::custom(u32::MAX), None);
    assert_eq!(SmpteRate::custom(2), Some(SmpteRate::Custom(2)));
    assert_eq!(SmpteRate::custom(1000), Some(SmpteRate::Custom(1000)));
}

#[test]
fn custom_rates_label_like_whole_rate_timecode() {
    let c2 = SmpteRate::Custom(2);
    assert_eq!(c2.format_frame(0), "00:00:00:00");
    assert_eq!(c2.format_frame(1), "00:00:00:01");
    assert_eq!(c2.format_frame(2), "00:00:01:00");
    assert_eq!(c2.frame_of_label(0, 0, 0, 2), None, "frame 2 does not exist at 2 fps");
    let c48 = SmpteRate::Custom(48);
    assert_eq!(c48.format_frame(48 * 3723 + 47), "01:02:03:47");
    assert_eq!(c48.parse("01:02:03:47", R), Some((48 * 3723 + 47) * 1000));
    let c1000 = SmpteRate::Custom(1000);
    assert_eq!(c1000.format_frame(999), "00:00:00:999", "three digits of frames");
    assert_eq!(c1000.format_frame(1000), "00:00:01:000");
    assert_eq!(c1000.frame_of_label(0, 0, 0, 1000), None);
    assert_eq!(c1000.frame_of_label(0, 0, 0, 999), Some(999));
    assert_eq!(c1000.parse("00:00:01:000", R), Some(R as usize));
    // 100 fps still reads two digits.
    assert_eq!(SmpteRate::Custom(100).format_frame(99), "00:00:00:99");
    assert_eq!(SmpteRate::Custom(101).format_frame(100), "00:00:00:100");
}

#[test]
fn custom_and_cd_round_trip_at_the_boundaries() {
    for fmt in [
        SmpteRate::Custom(2),
        SmpteRate::Custom(7),
        SmpteRate::Custom(100),
        SmpteRate::Custom(101),
        SmpteRate::Custom(999),
        SmpteRate::Custom(1000),
        SmpteRate::Cd75,
    ] {
        for rate_hz in [8000u32, 44_100, 48_000, 96_000] {
            for sample in [
                0usize,
                1,
                44,
                440,
                rate_hz as usize - 1,
                rate_hz as usize,
                59 * rate_hz as usize,
                60 * rate_hz as usize - 1,
                60 * rate_hz as usize,
                3600 * rate_hz as usize - 1,
                3600 * rate_hz as usize,
                3600 * rate_hz as usize + 17,
                100 * 60 * rate_hz as usize + 3,
            ] {
                let text = fmt.format(sample, rate_hz);
                let back = fmt.parse(&text, rate_hz).unwrap_or_else(|| panic!("{fmt:?} {text:?} did not parse"));
                assert_eq!(fmt.format(back, rate_hz), text, "{fmt:?} at {rate_hz} Hz, sample {sample}");
                assert_eq!(back as u64, fmt.first_sample(fmt.frame_number(sample, rate_hz), rate_hz));
                assert!(back <= sample);
            }
        }
        for n in (0..300).chain(tens_of_thousands()) {
            let (h, m, s, f) = fmt.label(n);
            assert_eq!(fmt.frame_of_label(h, m, s, f), Some(n), "{fmt:?} frame {n}");
        }
    }
}

/// Boundary frame indices spanning minute, hour, and disc lengths.
fn tens_of_thousands() -> impl Iterator<Item = u64> {
    (4_499..4_501).chain(269_990..270_010).chain(4_499_990..4_500_010)
}

#[test]
fn compact_disc_is_mm_ss_ff_at_75_frames() {
    let cd = SmpteRate::Cd75;
    assert_eq!(cd.ratio(), (75, 1));
    assert_eq!(cd.format_frame(0), "00:00:00");
    assert_eq!(cd.format_frame(74), "00:00:74");
    assert_eq!(cd.format_frame(75), "00:01:00");
    assert_eq!(cd.format_frame(75 * 60 - 1), "00:59:74");
    assert_eq!(cd.format_frame(75 * 60), "01:00:00");
    // No hours: minutes go on past 59 (an 80-minute disc is 360,000 frames).
    assert_eq!(cd.format_frame(75 * 3600), "60:00:00");
    assert_eq!(cd.format_frame(75 * 60 * 80 - 1), "79:59:74");
    assert_eq!(cd.format_frame(75 * 60 * 100), "100:00:00");
    assert_eq!(cd.frame_of_label(0, 0, 0, 75), None, "frame 75 does not exist");
    assert_eq!(cd.frame_of_label(0, 0, 60, 0), None, "second 60 does not exist");
    assert_eq!(cd.frame_of_label(0, 79, 59, 74), Some(75 * 60 * 80 - 1));
    // At 44.1 kHz a CD frame (sector) is exactly 588 samples.
    assert_eq!(cd.first_sample(1, 44_100), 588);
    assert_eq!(cd.format(588 * 75 * 60 - 1, 44_100), "00:59:74");
    assert_eq!(cd.format(588 * 75 * 60 + 587, 44_100), "01:00:00");
    assert_eq!(cd.parse("01:00:00", 44_100), Some(588 * 75 * 60));
    assert_eq!(cd.parse("80:00:00", 44_100), Some(588 * 75 * 60 * 80));
    assert_eq!(cd.parse("1:30", 44_100), Some(588 * 75 + 588 * 30), "ss:ff");
    assert_eq!(cd.parse("00:01:30", 44_100), Some(588 * 75 + 588 * 30));
    assert_eq!(cd.parse("74", 44_100), None, "one field is not a time");
    assert_eq!(cd.parse("01:75", 44_100), None);
    assert_eq!(cd.parse("1:00:00:00", 44_100), None, "no hours field");
    assert_eq!(cd.parse("60:00:00", 44_100), Some(588 * 75 * 3600));
}

#[test]
fn snapping_works_with_custom_and_cd() {
    // 100 fps at 48 kHz: 480 samples a frame.
    let c = SmpteRate::Custom(100);
    assert_eq!(c.snap(239, R, usize::MAX), 0);
    assert_eq!(c.snap(240, R, usize::MAX), 480);
    assert_eq!(c.snap(481, R, usize::MAX), 480);
    // CD at 44.1 kHz: 588 samples a frame.
    let cd = SmpteRate::Cd75;
    assert_eq!(cd.snap(293, 44_100, usize::MAX), 0);
    assert_eq!(cd.snap(294, 44_100, usize::MAX), 588);
    assert_eq!(cd.snap(588 * 5 + 100, 44_100, 588 * 5 + 100), 588 * 5);
    assert_eq!(cd.snap(588 * 5 + 400, 44_100, 588 * 5 + 400), 588 * 5 + 400, "never past the end");
}
