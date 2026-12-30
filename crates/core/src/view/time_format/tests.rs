//! Tests for timecode formatting, parsing, snapping, and digit-group scrubbing.

use super::*;
use crate::tempo::Tempo;

const HOUR: usize = 48_000 * 3600;

#[path = "tests/scrub_and_ticks.rs"]
mod scrub_and_ticks;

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
    assert_eq!(TimeFormat::Custom(30).menu_with_rate(), "Custom Frame Rate (30 fps)…");
}

#[test]
fn format_names_round_trip() {
    for f in TimeFormat::ALL {
        assert_eq!(TimeFormat::from_name(f.name()), Some(f));
    }
    assert_eq!(TimeFormat::from_name("nope"), None);
}
