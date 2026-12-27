//! K4.5: a mains hum finding suggests DeHummer at its mains frequency, and applying that fix
//! cuts the hum's harmonics and leaves the speech-band tones and the noise alone.

use wavcraft_core::check::{self, Finding, Kind, Severity};
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;

use super::fixtures::add_hum;
use super::{PI_F, RATE, TempDir, apply_one, assert_same_bits, content, doc_from, frame, of_kind, rescan, store};

/// The DeHummer operation a hum finding suggests, at `hz`.
fn dehummer_operation(hz: f64) -> check::fix::Operation {
    check::fix::Operation::Effect {
        id: "dehummer",
        settings: vec![("frequency", hz), ("q", 30.0), ("gain_db", -40.0), ("harmonics", 5.0), ("slope", 0.0), ("hum_only", 0.0)],
    }
}

#[test]
fn hum_fix_suggest_uses_dehummer_at_the_found_mains_frequency() {
    let finding =
        |value: f64| Finding { kind: Kind::MainsHum, severity: Severity::Warning, channel: Some(1), start: 0, end: 480_000, value, excess_db: 0.0 };
    let fix = check::fix::suggest(&finding(60.0)).expect("a hum finding suggests a fix");
    assert_eq!(fix.label, "DeHummer");
    assert_eq!(fix.channels, 0b10);
    assert_eq!(fix.range, 0..480_000);
    assert_eq!(fix.operation, dehummer_operation(60.0));
    assert_eq!(check::fix::suggest(&finding(50.0)).map(|f| f.operation), Some(dehummer_operation(50.0)));
    for value in [0.0, 39.9, 70.1, f64::NAN, f64::INFINITY] {
        assert_eq!(check::fix::suggest(&finding(value)), None, "value {value}");
    }
}

/// 20 s of seeded uniform noise at 0.02, a 1000 Hz tone at 0.1 and a 90 Hz tone at 0.05, plus 60 Hz
/// mains hum from 5 s to 15 s when `hum`.
fn hum_channel(seed: u32, hum: bool) -> Vec<f32> {
    let mut lcg = seed;
    let mut ch: Vec<f32> = (0..frame(20.0) as usize)
        .map(|n| {
            lcg = lcg.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (f64::from(lcg >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0) * 0.02;
            let t = n as f64 / f64::from(RATE);
            (noise + 0.1 * (2.0 * PI_F * 1000.0 * t).sin() + 0.05 * (2.0 * PI_F * 90.0 * t).sin()) as f32
        })
        .collect();
    if hum {
        add_hum(&mut ch, 60.0, 5.0, 15.0);
    }
    ch
}

/// The level of `hz` in `x`, dB: `20 log10(2 |sum x[n] e^{-j 2 pi hz n / RATE}| / len)`.
fn level_db(x: &[f32], hz: f64) -> f64 {
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (n, &s) in x.iter().enumerate() {
        let phase = 2.0 * PI_F * hz * n as f64 / f64::from(RATE);
        re += f64::from(s) * phase.cos();
        im -= f64::from(s) * phase.sin();
    }
    20.0 * (2.0 * (re * re + im * im).sqrt() / x.len() as f64).log10()
}

#[test]
fn hum_fix_is_one_step_and_undo_is_bit_identical() {
    let dir = TempDir::new("hum-apply");
    let s = store(&dir);
    let doc = doc_from(&s, &[hum_channel(1, true), hum_channel(2, false)]);
    let original = content(&doc);
    let mut history = History::new(doc, u64::MAX);

    let hums = of_kind(&rescan(&history), Kind::MainsHum);
    assert_eq!(hums.len(), 1, "{hums:?}");
    let finding = hums[0];
    assert_eq!(finding.channel, Some(0));
    assert_eq!(finding.value, 60.0);

    apply_one(&mut history, &finding, Crossfades::NONE);
    assert!(of_kind(&rescan(&history), Kind::MainsHum).is_empty(), "hum remains after its fix");

    assert!(history.undo().is_some(), "undo");
    assert_same_bits(history.current(), &original, "MainsHum undone");
}

#[test]
fn hum_fix_cuts_the_harmonics_and_leaves_the_rest() {
    let dir = TempDir::new("hum-spectrum");
    let s = store(&dir);
    let doc = doc_from(&s, &[hum_channel(1, true), hum_channel(2, false)]);
    let original = content(&doc);
    let mut history = History::new(doc, u64::MAX);

    let hums = of_kind(&rescan(&history), Kind::MainsHum);
    assert_eq!(hums.len(), 1, "{hums:?}");
    let finding = hums[0];
    apply_one(&mut history, &finding, Crossfades::NONE);

    let after = content(history.current());
    let band = frame(7.0) as usize..frame(13.0) as usize;
    let (before, fixed) = (&original[0][band.clone()], &after[0][band]);
    for hz in [60.0, 120.0, 180.0, 240.0, 300.0] {
        let drop = level_db(before, hz) - level_db(fixed, hz);
        assert!(drop >= 30.0, "{hz} Hz dropped only {drop} dB");
    }
    // 90 Hz sits 30 Hz from the 60 Hz and 120 Hz cuts; at Q 30 their skirts move it up to 2.5 dB.
    let skirt = (level_db(fixed, 90.0) - level_db(before, 90.0)).abs();
    assert!(skirt < 3.0, "90 Hz changed by {skirt} dB");
    let tone = (level_db(fixed, 1000.0) - level_db(before, 1000.0)).abs();
    assert!(tone < 0.5, "1000 Hz changed by {tone} dB");
    // The noise: total power over 400 Hz to 5 kHz in 37 Hz steps, clear of the 1000 Hz tone. One
    // frequency of noise swings with phase, so the power of many is compared.
    let power = |x: &[f32]| -> f64 {
        let sum: f64 =
            (0..125).map(|k| 400.0 + 37.0 * f64::from(k)).filter(|hz| (hz - 1000.0).abs() > 50.0).map(|hz| 10f64.powf(level_db(x, hz) / 10.0)).sum();
        10.0 * sum.log10()
    };
    let noise = (power(fixed) - power(before)).abs();
    assert!(noise < 0.5, "the noise band changed by {noise} dB");

    assert_eq!(
        after[1].iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        original[1].iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        "channel 1 changed"
    );
    let len = original[0].len();
    for i in (0..finding.start as usize).chain(finding.end as usize..len) {
        assert_eq!(after[0][i].to_bits(), original[0][i].to_bits(), "channel 0 frame {i} outside the finding's range changed");
    }
}
