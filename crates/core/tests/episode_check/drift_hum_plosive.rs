//! Loudness drift, 50/60 Hz mains hum, and plosive burst boundary detection tests.

use wavcraft_core::check::{Kind, Severity};

use super::{PI_F, RATE, SECONDS, add_hum, assert_near, clean, frame, long_clean, of_kind, scan, set_noise_floor, speechlike_for};

#[test]
fn loudness_drift_is_reported_at_the_planted_start() {
    // 12 s at +9 LU (x2.82) in a 240 s file (a shorter one would raise the integrated loudness too
    // close to the loud section for it to be 6 LU over it), on both channels.
    let (mut ch0, mut ch1) = long_clean();
    let section = (frame(101.0), frame(113.0));
    for ch in [&mut ch0, &mut ch1] {
        for x in &mut ch[section.0 as usize..section.1 as usize] {
            *x *= 2.818_383;
        }
    }
    let report = scan(&ch0, &ch1);
    let drift = of_kind(&report, Kind::LoudnessDrift);
    assert_eq!(drift.len(), 1, "{drift:?}");
    assert_eq!((drift[0].channel, drift[0].severity), (None, Severity::Warning));
    assert_near("drift start", drift[0].start, section.0);
    assert_near("drift end", drift[0].end, section.1);
    assert!(drift[0].value > 6.0 && drift[0].value < 10.0, "deviation {} LU", drift[0].value);
}

#[test]
fn a_quiet_stretch_reports_negative_drift() {
    // 16 s at -9 LU (x0.3548) in a 240 s file, on both channels. Only the 3 s readings at least 6 LU
    // under the file count, which is about 2 s less than the section; 16 s leaves the 10 s minimum
    // clear. A 12 s section falls just short of it.
    let (mut ch0, mut ch1) = long_clean();
    let section = (frame(101.0), frame(117.0));
    for ch in [&mut ch0, &mut ch1] {
        for x in &mut ch[section.0 as usize..section.1 as usize] {
            *x *= 0.354_813;
        }
    }
    let report = scan(&ch0, &ch1);
    let drift = of_kind(&report, Kind::LoudnessDrift);
    assert_eq!(drift.len(), 1, "{drift:?}");
    assert!(drift[0].value > -10.0 && drift[0].value < -6.0, "deviation {} LU", drift[0].value);
}

#[test]
fn mains_hum_is_reported_with_its_frequency() {
    for hz in [60.0, 50.0] {
        let (mut ch0, ch1) = clean();
        let region = (frame(5.0), frame(15.0));
        add_hum(&mut ch0, hz, 5.0, 15.0);
        let report = scan(&ch0, &ch1);
        let hum = of_kind(&report, Kind::MainsHum);
        assert_eq!(hum.len(), 1, "{hz} Hz: {hum:?}");
        assert_eq!((hum[0].channel, hum[0].severity, hum[0].value), (Some(0), Severity::Warning, hz));
        assert_near(&format!("{hz} Hz hum start"), hum[0].start, region.0);
        assert_near(&format!("{hz} Hz hum end"), hum[0].end, region.1);
    }
}

#[test]
fn a_40_hz_burst_in_a_gap_is_a_plosive() {
    let (mut ch0, ch1) = clean();
    let at = frame(5.55);
    for n in 0..frame(0.08) as usize {
        let t = n as f64 / f64::from(RATE);
        ch0[at as usize + n] += (0.3 * (-t / 0.025).exp() * (2.0 * PI_F * 40.0 * t).sin()) as f32;
    }
    let report = scan(&ch0, &ch1);
    let plosive = of_kind(&report, Kind::Plosive);
    assert_eq!(plosive.len(), 1, "{plosive:?}");
    assert_eq!((plosive[0].channel, plosive[0].severity), (Some(0), Severity::Warning));
    assert_near("plosive start", plosive[0].start, at);
    assert_near("plosive end", plosive[0].end, at + 3_840);
}

#[test]
fn clean_long_speech_reports_none_of_the_new_kinds() {
    let (ch0, ch1) = long_clean();
    let report = scan(&ch0, &ch1);
    for kind in [Kind::LoudnessDrift, Kind::MainsHum, Kind::Plosive] {
        assert!(of_kind(&report, kind).is_empty(), "{kind:?}: {:?}", of_kind(&report, kind));
    }
}

/// A burst in a gap with 50 Hz hum under it must not grow over the hum. The burst is 0.6, twice
/// `every_fault()`'s: at 0.3 it does not trigger here, and at 0.6 its tail stays over the hum
/// (about 0.018 low-band RMS) to the end of its 80 ms.
#[test]
fn a_burst_over_hum_does_not_grow_over_the_hum() {
    let (mut ch0, ch1) = (speechlike_for(1, 120.0, SECONDS, 0.0), speechlike_for(2, 150.0, SECONDS, 0.0));
    set_noise_floor(&mut ch0, 3, 5.5, 6.0);
    add_hum(&mut ch0, 50.0, 5.3, 6.2);
    let at = frame(5.55);
    for n in 0..frame(0.08) as usize {
        let t = n as f64 / f64::from(RATE);
        ch0[at as usize + n] += (0.6 * (-t / 0.025).exp() * (2.0 * PI_F * 40.0 * t).sin()) as f32;
    }
    let plosives = of_kind(&scan(&ch0, &ch1), Kind::Plosive);
    assert_eq!(plosives.len(), 1, "{plosives:?}");
    let p = plosives[0];
    assert_eq!(p.channel, Some(0), "{p:?}");
    assert!(p.start.abs_diff(at) <= frame(0.01), "start {} vs {at}", p.start);
    assert!((p.end - p.start).abs_diff(frame(0.08)) <= frame(0.02), "length {} frames", p.end - p.start);
}

/// A burst followed straight away by voiced speech, no gap, must stop at the burst's end and not
/// grow into the speech: a 100 Hz voice's low band passes the 10 % peak floor, but it is not
/// low-dominant (K4.4a, the owner's ruling of 2026-11-17).
#[test]
fn a_burst_then_speech_does_not_grow_into_the_speech() {
    for f0 in [100.0, 150.0] {
        let (mut ch0, ch1) = (speechlike_for(1, f0, SECONDS, 0.0), speechlike_for(2, 150.0, SECONDS, 0.0));
        // Quiet only before and under the burst; the voice resumes at 5.63 s, the burst's end.
        set_noise_floor(&mut ch0, 3, 5.0, 5.63);
        let (at, burst_end) = (frame(5.55), frame(5.63));
        for n in 0..frame(0.08) as usize {
            let t = n as f64 / f64::from(RATE);
            ch0[at as usize + n] += (0.6 * (-t / 0.025).exp() * (2.0 * PI_F * 40.0 * t).sin()) as f32;
        }
        let plosives = of_kind(&scan(&ch0, &ch1), Kind::Plosive);
        let near: Vec<_> = plosives.iter().filter(|p| p.channel == Some(0) && p.start < frame(6.5) && p.end > frame(5.0)).collect();
        assert_eq!(near.len(), 1, "f0 {f0}: {near:?}");
        let p = near[0];
        assert!(p.start.abs_diff(at) <= frame(0.01), "f0 {f0}: start {} vs {at}", p.start);
        assert!(p.end.abs_diff(burst_end) <= frame(0.01), "f0 {f0}: end {} vs burst end {burst_end}", p.end);
    }
}
