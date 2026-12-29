use std::sync::atomic::AtomicBool;

use super::*;
use crate::check::{Finding, Kind, Severity};
use crate::doc::DocState;
use crate::doc::edit::{Crossfades, EditError};
use crate::effects::{Effect, HighPass};

fn finding(kind: Kind, channel: Option<usize>, start: u64, end: u64, value: f64) -> Finding {
    Finding { kind, severity: Severity::Warning, channel, start, end, value, excess_db: 0.0 }
}

fn operation_of(finding: &Finding) -> Option<Operation> {
    suggest(finding).map(|fix| fix.operation)
}

fn effect(id: &'static str, settings: Vec<(&'static str, f64)>) -> Option<Operation> {
    Some(Operation::Effect { id, settings })
}

#[test]
fn every_named_kind_has_one_fix() {
    let drift_up = finding(Kind::LoudnessDrift, None, 0, 480_000, 8.0);
    assert_eq!(operation_of(&drift_up), effect("amplify", vec![("left_db", -8.0), ("right_db", -8.0)]));
    assert_eq!(suggest(&drift_up).map(|f| (f.label, f.channels)), Some(("Amplify", ALL_CHANNELS)));

    let drift_down = finding(Kind::LoudnessDrift, None, 0, 480_000, -8.0);
    assert_eq!(operation_of(&drift_down), effect("amplify", vec![("left_db", 8.0), ("right_db", 8.0)]));

    let dead_air = finding(Kind::DeadAir, None, 768_000, 936_000, -70.0);
    let fix = suggest(&dead_air);
    assert_eq!(fix.as_ref().map(|f| f.range.clone()), Some(768_000..936_000));
    assert_eq!(fix.map(|f| f.operation), Some(Operation::Delete));

    let hum = finding(Kind::MainsHum, Some(1), 0, 480_000, 60.0);
    assert_eq!(
        operation_of(&hum),
        effect("dehummer", vec![("frequency", 60.0), ("q", 30.0), ("gain_db", -40.0), ("harmonics", 5.0), ("slope", 0.0), ("hum_only", 0.0)])
    );
    assert_eq!(suggest(&hum).map(|f| (f.label, f.channels)), Some(("DeHummer", 0b10)));

    let plosive = finding(Kind::Plosive, Some(0), 48_000, 96_000, -20.0);
    assert_eq!(operation_of(&plosive), effect("high_pass", vec![("cutoff", 120.0), ("slope", 1.0)]));
    // Slope choice 1 is the second of High-Pass Filter's choices: 24 dB per octave.
    let slope_desc = HighPass.parameters().iter().find(|p| p.id == "slope");
    assert_eq!(slope_desc.and_then(|p| p.choices.get(1).copied()), Some("24"));
    assert_eq!(suggest(&plosive).map(|f| f.channels), Some(0b1));

    let dc = finding(Kind::DcOffset, Some(0), 0, 480_000, 0.03);
    assert_eq!(operation_of(&dc), effect("dc_offset", Vec::new()));

    let clipping = finding(Kind::Clipping, Some(0), 0, 480_000, 1.0);
    assert_eq!(operation_of(&clipping), Some(Operation::DeClip { threshold_db: -0.1, min_run: 3 }));
    assert_eq!(suggest(&clipping).map(|f| (f.label, f.channels)), Some(("DeClipper", 0b1)));

    // Intersample excess 2.9 dB (-0.5 over a sample peak of -3.4): the limiter goes that far
    // below the -1 dBTP ceiling.
    let over = Finding { excess_db: 2.9, ..finding(Kind::TruePeak, Some(1), 0, 480_000, -0.5) };
    let limit_db: f64 = -1.0 - 2.9 - 0.3;
    assert!((limit_db + 4.2).abs() < 1e-9);
    assert_eq!(suggest(&over).map(|f| f.range), Some(0..480_012));
    let mid = Finding { excess_db: 2.9, ..finding(Kind::TruePeak, Some(1), 100, 101, -0.5) };
    assert_eq!(suggest(&mid).map(|f| f.range), Some(88..113));
    assert_eq!(
        operation_of(&over),
        effect(
            "dynamics",
            vec![
                ("comp_on", 0.0),
                ("expand_on", 0.0),
                ("limit_on", 1.0),
                ("comp_ratio", 1.0),
                ("expand_ratio", 1.0),
                ("limit_db", limit_db),
                ("lookahead_ms", 5.0)
            ]
        )
    );
    assert_eq!(suggest(&over).map(|f| (f.label, f.channels)), Some(("Limiter", 0b10)));
}

#[test]
fn the_support_constant_covers_the_scan_interpolator() {
    // soundcraft's meter (12 taps) is private; the scan's own interpolator is `HALF_TAPS`.
    assert_eq!(TRUE_PEAK_SUPPORT_FRAMES, 12);
    assert!(TRUE_PEAK_SUPPORT_FRAMES >= crate::check::HALF_TAPS as u64);
}

#[test]
fn no_true_peak_fix_when_the_limit_is_out_of_reach() {
    let tp = |excess_db: f64| Finding { excess_db, ..finding(Kind::TruePeak, Some(0), 0, 480_000, -0.5) };
    // Excess 70 dB: limit_db would be -71.3, below -60.
    assert_eq!(suggest(&tp(70.0)), None);
    // Negative excess: limit_db above 0.
    assert_eq!(suggest(&tp(-10.0)), None);
    assert_eq!(suggest(&tp(f64::NAN)), None);
    assert_eq!(suggest(&tp(f64::INFINITY)), None);
    assert!(suggest(&tp(0.0)).is_some());
}

#[test]
fn no_fix_for_an_empty_range_a_gain_out_of_reach_or_a_channel_past_the_mask() {
    assert_eq!(suggest(&finding(Kind::DeadAir, None, 100, 100, -70.0)), None);
    assert_eq!(suggest(&finding(Kind::LoudnessDrift, None, 0, 480_000, -45.0)), None);
    assert_eq!(suggest(&finding(Kind::LoudnessDrift, None, 0, 480_000, f64::NAN)), None);
    assert_eq!(suggest(&finding(Kind::DcOffset, Some(64), 0, 480_000, 0.03)), None);
    assert_eq!(suggest(&finding(Kind::DcOffset, Some(63), 0, 480_000, 0.03)).map(|f| f.channels), Some(1u64 << 63));
}

fn doc(name: &str, frames: usize) -> DocState {
    use crate::doc::{Channel, Piece, SourceFormat};
    use crate::store::{Store, StoreOptions};
    let dir = std::env::temp_dir().join(format!("wavcraft-fix-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = Store::create_with(&dir, StoreOptions::default()).unwrap();
    let data = vec![0.25f32; frames];
    let ch = Channel::from_pieces([Piece::whole(store.append(&data).unwrap()).unwrap()]);
    DocState::new(store, vec![ch], 48_000, SourceFormat::synthetic(48_000, 1)).unwrap()
}

fn fix_of(operation: Operation) -> Fix {
    Fix { label: "Test", range: 1000..2000, channels: ALL_CHANNELS, operation }
}

#[test]
fn a_cancel_flag_already_set_stops_a_delete_and_an_effect_fix() {
    let d = doc("cancel", 4800);
    let cancel = AtomicBool::new(true);
    let xf = Crossfades::default();
    let delete = fix_of(Operation::Delete);
    assert!(matches!(apply(&d, &delete, xf, &cancel), Err(EditError::Cancelled)));
    let dc = fix_of(Operation::Effect { id: "dc_offset", settings: Vec::new() });
    assert!(matches!(apply(&d, &dc, xf, &cancel), Err(EditError::Cancelled)));
    assert_eq!(d.len_frames(), 4800);
}

#[test]
fn progress_rises_to_one_for_a_delete_and_an_effect() {
    let d = doc("progress", 4800);
    let cancel = AtomicBool::new(false);
    for operation in [Operation::Delete, Operation::Effect { id: "dc_offset", settings: Vec::new() }] {
        let mut seen = Vec::new();
        let edit = apply_with_progress(&d, &fix_of(operation), Crossfades::default(), &cancel, &mut |p| seen.push(p));
        assert!(edit.is_ok());
        assert_eq!(seen.first(), Some(&0.0));
        assert_eq!(seen.last(), Some(&1.0));
        assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
        assert!(seen.iter().any(|&p| p > 0.0 && p < 1.0), "{seen:?}");
    }
}
