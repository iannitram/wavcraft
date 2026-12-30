//! Unit tests for standard SMPTE timecode labels, drop-frame math, and parsing.

use super::*;

mod custom_cd;

const R: u32 = 48_000;

#[test]
fn labels_at_whole_rates() {
    // 1 h 2 min 3 s and 15 frames at each whole rate is that many timecode frames in.
    for (rate, fps) in [(SmpteRate::Fps24, 24u64), (SmpteRate::Fps25, 25), (SmpteRate::Fps30, 30), (SmpteRate::Fps5994, 60)] {
        let n = (3723 * fps) + 15;
        assert_eq!(rate.label(n), (1, 2, 3, 15), "{rate:?}");
        assert_eq!(rate.frame_of_label(1, 2, 3, 15), Some(n));
    }
    assert_eq!(SmpteRate::Fps24.format_frame(24), "00:00:01:00");
    assert_eq!(SmpteRate::Fps25.format_frame(24), "00:00:00:24");
    assert_eq!(SmpteRate::Fps25.frame_of_label(0, 0, 0, 25), None, "frame 25 does not exist at 25 fps");
    assert_eq!(SmpteRate::Fps5994.frame_of_label(0, 0, 0, 59).map(|n| SmpteRate::Fps5994.format_frame(n)), Some("00:00:00:59".into()));
}

#[test]
fn drop_frame_skips_two_numbers_each_minute_but_the_tenth() {
    let df = SmpteRate::Fps2997Df;
    // The last frame of the first minute, then the first of the next, which is numbered 02.
    assert_eq!(df.format_frame(1799), "00:00:59;29");
    assert_eq!(df.format_frame(1800), "00:01:00;02");
    assert_eq!(df.format_frame(1801), "00:01:00;03");
    // The second minute drops two as well; the tenth minute does not.
    assert_eq!(df.format_frame(1800 + 1798 - 1), "00:01:59;29");
    assert_eq!(df.format_frame(1800 + 1798), "00:02:00;02");
    assert_eq!(df.format_frame(17_981), "00:09:59;29");
    assert_eq!(df.format_frame(17_982), "00:10:00;00");
    assert_eq!(df.format_frame(17_983), "00:10:00;01");
    assert_eq!(df.format_frame(17_982 + 1800), "00:11:00;02");
    // An hour of drop-frame is 107,892 timecode frames (6 x 17,982) and starts a new hour.
    assert_eq!(df.format_frame(107_892), "01:00:00;00");
    // Non-drop does not skip.
    assert_eq!(SmpteRate::Fps2997Ndf.format_frame(1800), "00:01:00:00");
    assert_eq!(SmpteRate::Fps2997Ndf.format_frame(1799), "00:00:59:29");
}

#[test]
fn drop_frame_labels_that_do_not_exist_are_refused() {
    let df = SmpteRate::Fps2997Df;
    assert_eq!(df.frame_of_label(0, 1, 0, 0), None);
    assert_eq!(df.frame_of_label(0, 1, 0, 1), None);
    assert_eq!(df.frame_of_label(0, 1, 0, 2), Some(1800));
    assert_eq!(df.frame_of_label(0, 10, 0, 0), Some(17_982), "the tenth minute keeps its 0 and 1");
    assert_eq!(df.frame_of_label(0, 1, 1, 0), Some(1828), "only the first second of the minute drops");
    assert_eq!(df.frame_of_label(0, 60, 0, 0), None);
    assert_eq!(df.frame_of_label(0, 0, 60, 0), None);
}

#[test]
fn every_timecode_frame_round_trips_through_its_label() {
    for rate in SmpteRate::ALL {
        // Boundaries of the drop minutes and the tenths matter most; sweep around them and a
        // stretch past an hour.
        let mut ns: Vec<u64> = (0..4000).collect();
        ns.extend(17_900..18_100);
        ns.extend(107_800..108_000);
        ns.extend(215_700..215_900);
        for n in ns {
            let (h, m, s, f) = rate.label(n);
            assert_eq!(rate.frame_of_label(h, m, s, f), Some(n), "{rate:?} frame {n} = {h}:{m}:{s}:{f}");
        }
    }
    // And no label repeats.
    let df = SmpteRate::Fps2997Df;
    let mut seen = std::collections::HashSet::new();
    for n in 0..200_000 {
        assert!(seen.insert(df.label(n)), "label repeated at {n}");
    }
}

#[test]
fn parse_and_format_round_trip_in_samples() {
    for rate_hz in [8000u32, 22_050, 44_100, 48_000, 96_000] {
        for fmt in SmpteRate::ALL {
            for sample in [
                0usize,
                1,
                441,
                999,
                rate_hz as usize - 1,
                rate_hz as usize,
                12_345_678,
                60 * rate_hz as usize - 1,
                60 * rate_hz as usize,
                600 * rate_hz as usize + 7,
                3600 * rate_hz as usize + 17,
            ] {
                let text = fmt.format(sample, rate_hz);
                let back = fmt.parse(&text, rate_hz).unwrap_or_else(|| panic!("{fmt:?} {text:?} did not parse"));
                assert_eq!(fmt.format(back, rate_hz), text, "{fmt:?} at {rate_hz} Hz, sample {sample}");
                assert!(back <= sample, "the parsed sample is the first of its frame");
                assert_eq!(back, fmt.first_sample(fmt.frame_number(sample, rate_hz), rate_hz) as usize);
            }
        }
    }
}

#[test]
fn samples_land_in_the_right_frame_at_29_97() {
    let ndf = SmpteRate::Fps2997Ndf;
    // One real second at 48 kHz is 29.97 frames: still frame 29 (the 30th) of second 0.
    assert_eq!(ndf.format(48_000, R), "00:00:00:29");
    // The 30th frame begins at 30 x 1001 / 30000 s = 1.001 s = 48,048 samples.
    assert_eq!(ndf.first_sample(30, R), 48_048);
    assert_eq!(ndf.format(48_047, R), "00:00:00:29");
    assert_eq!(ndf.format(48_048, R), "00:00:01:00");
    // Drop-frame stays within a frame of the clock over ten minutes: 17,982 frames last
    // 17,982 x 1001 / 30000 s = 599.999... s, about 600 s.
    let ten_min = SmpteRate::Fps2997Df.first_sample(17_982, R);
    assert!(ten_min.abs_diff(600 * u64::from(R)) < 48_000 / 29, "{ten_min}");
    assert_eq!(SmpteRate::Fps2997Df.format(ten_min as usize, R), "00:10:00;00");
    // Whole rates are exact.
    assert_eq!(SmpteRate::Fps25.first_sample(25, R), 48_000);
    assert_eq!(SmpteRate::Fps24.format(48_000 + 2_000, R), "00:00:01:01");
}

#[test]
fn typed_timecodes() {
    let df = SmpteRate::Fps2997Df;
    assert_eq!(df.parse("00:01:00;02", R), Some(df.first_sample(1800, R) as usize));
    assert_eq!(df.parse("00:01:00:02", R), df.parse("00:01:00;02", R), "either separator reads");
    assert_eq!(df.parse("00:01:00;00", R), None, "dropped number");
    assert_eq!(df.parse("1:00;02", R), df.parse("00:01:00;02", R), "leading fields may be left off");
    assert_eq!(SmpteRate::Fps30.parse("1:15", R), Some(48_000 + 24_000));
    assert_eq!(SmpteRate::Fps25.parse("0:0:1:25", R), None);
    for bad in ["", "5", "a:b", "1:2:3:4:5", "00:00:00:-1", "00:00::01", "1.5:00"] {
        assert_eq!(SmpteRate::Fps30.parse(bad, R), None, "{bad:?}");
    }
    assert_eq!(SmpteRate::Fps30.parse("00:00:01:00", 0), None);
}

#[test]
fn ticks_name_the_nearest_frame() {
    assert_eq!(SmpteRate::Fps25.format_seconds(1.0), "00:00:01:00");
    assert_eq!(SmpteRate::Fps24.format_seconds(0.5), "00:00:00:12");
    // 60 s is timecode frame 1,798.2: frame 1,798 is still in the first minute.
    assert_eq!(SmpteRate::Fps2997Df.format_seconds(60.0), "00:00:59;28");
    assert_eq!(SmpteRate::Fps2997Df.format_seconds(60.07), "00:01:00;02");
}
