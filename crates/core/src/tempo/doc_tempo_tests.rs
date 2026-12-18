use super::*;

#[test]
fn the_start_and_known_positions_read_as_expected() {
    let t = Tempo::default(); // 120 bpm, 4/4: a beat is 0.5 s, a bar 2 s
    assert_eq!(t.format(0, 48_000), "1:1.000");
    assert_eq!(t.format(24_000, 48_000), "1:2.000");
    assert_eq!(t.format(96_000, 48_000), "2:1.000");
    assert_eq!(t.format(96_000 + 48_000 + 12_000, 48_000), "2:3.480");
    let waltz = Tempo::new(60.0, 3, 4).unwrap(); // a beat is 1 s, a bar 3 s
    assert_eq!(waltz.format(48_000 * 7, 48_000), "3:2.000");
    let eighths = Tempo::new(120.0, 6, 8).unwrap(); // a beat is 0.25 s
    assert_eq!(eighths.format(12_000 * 7, 48_000), "2:2.000");
}

#[test]
fn parse_and_format_round_trip() {
    for t in [Tempo::default(), Tempo::new(93.5, 3, 4).unwrap(), Tempo::new(200.0, 7, 8).unwrap(), Tempo::new(47.0, 5, 4).unwrap()] {
        for rate in [8000u32, 22_050, 44_100, 48_000, 96_000] {
            for frame in [0usize, 1, 7, 441, 4410, rate as usize - 1, rate as usize, 12_345_678, 3600 * rate as usize + 17] {
                let text = t.format(frame, rate);
                let back = t.parse(&text, rate).unwrap_or_else(|| panic!("{text:?} did not parse"));
                assert_eq!(t.format(back, rate), text, "{t:?} at {rate} Hz, frame {frame}");
                assert!(back <= frame, "the parsed frame is the first with that text");
            }
        }
    }
}

#[test]
fn typed_forms_and_refusals() {
    let t = Tempo::default();
    // The first frame that reads so: up to half a tick (about 10 frames here) before the exact one.
    let near = |text: &str, exact: usize| {
        let f = t.parse(text, 48_000).unwrap();
        assert!(f <= exact && exact - f <= 12, "{text}: {f} vs {exact}");
        assert_eq!(t.format(f, 48_000), t.format(exact, 48_000));
    };
    near("2:1.000", 96_000);
    near("2:1", 96_000);
    near("2", 96_000);
    near(" 1:3.480 ", 48_000 + 12_000);
    for bad in ["", "x", "0:1.000", "1:0.000", "1:5.000", "1:1.960", "1:1.", "1:1.x", "-1:1.000", "1:1:1"] {
        assert_eq!(t.parse(bad, 48_000), None, "{bad:?}");
    }
    assert_eq!(t.parse("1:1.000", 0), None);
}

#[test]
fn huge_bar_numbers_are_refused_quickly() {
    let t = Tempo::default();
    let started = std::time::Instant::now();
    for huge in ["9223372036854775807", "9223372036854775807:1.000", "4611686018427387904:4.959", "99999999999", "1800002"] {
        assert_eq!(t.parse(huge, 48_000), None, "{huge}");
        assert_eq!(Tempo::new(20.0, 32, 1).unwrap().parse(huge, 192_000), None, "{huge}");
    }
    assert!(started.elapsed().as_secs() < 2, "refusal must not scale with the input");
}

#[test]
fn boundary_bars_parse() {
    let t = Tempo::default(); // a bar is 2 s: bar 1_800_001 starts at exactly the cap
    let f = t.parse("1800001:1.000", 48_000).expect("the last accepted bar");
    assert_eq!(t.format(f, 48_000), "1800001:1.000");
    assert_eq!(t.parse("1800002", 48_000), None);
    assert!(t.parse("1000000:4.959", 48_000).is_some());
}

#[test]
fn tempo_and_meter_are_checked() {
    assert!(Tempo::new(19.9, 4, 4).is_none());
    assert!(Tempo::new(400.1, 4, 4).is_none());
    assert!(Tempo::new(f64::NAN, 4, 4).is_none());
    assert!(Tempo::new(120.0, 0, 4).is_none());
    assert!(Tempo::new(120.0, 4, 3).is_none());
    assert_eq!(Tempo::parse_meter("3/4"), Some((3, 4)));
    assert_eq!(Tempo::parse_meter("6 / 8"), Some((6, 8)));
    assert_eq!(Tempo::parse_meter("4/5"), None);
    assert_eq!(Tempo::parse_meter("44"), None);
    assert_eq!(Tempo::new(93.5, 4, 4).unwrap().bpm_text(), "93.5");
    assert_eq!(Tempo::default().bpm_text(), "120");
}

#[test]
fn ruler_labels_follow_the_tempo() {
    let t = Tempo::default();
    assert_eq!(t.format_tick(2.0, 44_100), "2:1.000");
    assert_eq!(t.format_tick(0.5, 44_100), "1:2.000");
    assert!((t.bar_seconds() - 2.0).abs() < 1e-12 && (t.beat_seconds() - 0.5).abs() < 1e-12);
}
