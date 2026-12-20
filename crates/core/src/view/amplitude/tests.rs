use super::*;

#[test]
fn vertical_zoom_stays_within_its_limits() {
    let mut z = AmpZoom::default();
    z.by(0.5);
    assert_eq!(z.get(), 1.0, "never below the full range");
    for _ in 0..40 {
        z.by(2.0);
    }
    assert_eq!(z.get(), AmpZoom::MAX);
    z.by(f32::NAN);
    z.by(0.0);
    z.by(-2.0);
    assert_eq!(z.get(), AmpZoom::MAX);
}

#[test]
fn scale_names_round_trip() {
    for s in AmpScale::ALL {
        assert_eq!(AmpScale::parse(s.name()), Some(s));
    }
    assert_eq!(AmpScale::parse(" DB "), Some(AmpScale::Db));
    assert_eq!(AmpScale::parse("furlongs"), None);
}

#[test]
fn labels_follow_the_scale() {
    assert_eq!(AmpScale::Percent.label(0.5), "50");
    assert_eq!(AmpScale::Percent.label(-1.0), "-100");
    assert_eq!(AmpScale::Samples.label(0.5), "16384");
    assert_eq!(AmpScale::Normalized.label(0.25), "0.25");
    assert_eq!(AmpScale::Db.label(0.5), "-6");
    assert_eq!(AmpScale::Db.label(-1.0), "0");
    assert_eq!(AmpScale::Db.label(0.0), "-inf");
}

#[test]
fn linear_ticks_are_round_and_spaced() {
    // 100 px half height at zoom 1: percent marks every 20 or more px apart.
    let t = AmpScale::Percent.ticks(AmpZoom::full(), 100.0, 25.0);
    let labels: Vec<_> = t.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels, ["0", "25", "50", "75", "100"], "25 % is 25 px at 100 px per 100 %");
    assert!(t.windows(2).all(|w| (w[1].amp - w[0].amp) * 100.0 >= 24.9));
    // Zoomed 4x: only the lowest quarter is in view, with finer marks.
    let z = {
        let mut z = AmpZoom::full();
        z.by(4.0);
        z
    };
    let t = AmpScale::Normalized.ticks(z, 100.0, 40.0);
    assert!(t.iter().all(|t| t.amp <= 0.25 + 1e-6), "{t:?}");
    assert!(t.len() >= 3 && t[0].amp == 0.0);
    // Sample values at full range.
    let t = AmpScale::Samples.ticks(AmpZoom::full(), 100.0, 25.0);
    assert_eq!(t.last().map(|t| t.label.as_str()), Some("30000"), "{t:?}");
}

#[test]
fn decibel_ticks_start_at_full_scale_and_thin_out_when_crowded() {
    let roomy = AmpScale::Db.ticks(AmpZoom::full(), 200.0, 20.0);
    assert_eq!(roomy[0], Tick { amp: 1.0, label: "0".to_string() });
    assert!(roomy.iter().any(|t| t.label == "-6"));
    let tight = AmpScale::Db.ticks(AmpZoom::full(), 40.0, 20.0);
    assert!(tight.len() < roomy.len());
    // Marks are in descending level, never closer than the gap.
    for w in roomy.windows(2) {
        assert!(w[1].amp < w[0].amp);
        assert!((w[0].amp - w[1].amp) * 200.0 >= 19.9);
    }
    // Zoomed 8x: nothing above one eighth of full scale (-18 dB) is in view.
    let mut z = AmpZoom::full();
    z.by(8.0);
    let t = AmpScale::Db.ticks(z, 100.0, 20.0);
    assert!(t.iter().all(|t| t.amp <= 0.125 + 1e-4), "{t:?}");
}
