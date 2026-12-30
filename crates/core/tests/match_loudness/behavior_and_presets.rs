//! Undo, tolerance, preset, cancellation, and acceptance tests for Match Loudness.

use super::*;

#[test]
fn one_undoable_step_and_the_original_comes_back() {
    let t = TempDir::new("undo");
    let s = sine(10.0, 1000.0, -30.0);
    let doc = doc_from(&t.0, &[s.clone(), s.clone()]);
    let before = read_all(&doc, 0);
    let r = go(&doc, &Target::PODCAST);
    let mut h = History::new(doc, 1 << 30);
    assert_eq!(h.steps().len(), 1);
    h.push_edit(r.edit);
    assert_eq!(h.steps().len(), 2);
    assert_eq!(h.undo_label(), Some("Match Loudness"));
    h.undo();
    assert_eq!(read_all(h.current(), 0), before);
}

#[test]
fn a_file_already_within_tolerance_is_left_alone() {
    let t = TempDir::new("within");
    let s = sine(10.0, 1000.0, -16.2);
    let doc = doc_from(&t.0, &[s.clone(), s]);
    let r = go(&doc, &Target::PODCAST);
    assert!(r.edit.is_noop());
    assert_eq!(r.gain_db, 0.0);
}

#[test]
fn silence_has_nothing_to_match() {
    let t = TempDir::new("silent");
    let doc = doc_from(&t.0, &[vec![0.0; 5 * RATE as usize], vec![0.0; 5 * RATE as usize]]);
    assert!(run(&doc, &Target::PODCAST, None, &AtomicBool::new(false), &mut |_| {}).is_err());
}

#[test]
fn the_broadcast_preset_reaches_minus_23() {
    let t = TempDir::new("broadcast");
    let s = sine(15.0, 1000.0, -35.0);
    let doc = doc_from(&t.0, &[s.clone(), s]);
    let r = go(&doc, &PRESETS[1].1);
    assert!((meas(&r.edit.state).integrated_lufs + 23.0).abs() < 0.5);
    assert_eq!(PRESETS[0].0, "Podcast (-16 LUFS, -1 dBTP)");
}

#[test]
fn plan_caps_the_gain_without_the_limiter_and_asks_for_it_with() {
    let m = Loudness { frames: 1, integrated_lufs: -30.0, range_lu: 3.0, true_peak_dbtp: -12.0, sample_peak_dbfs: -12.0, max_momentary_lufs: -28.0 };
    let on = plan(&m, &Target::PODCAST).unwrap();
    assert!(on.limiter && (on.gain_db - 14.0).abs() < 1e-9);
    let off = plan(&m, &Target { limit: false, ..Target::PODCAST }).unwrap();
    assert!(off.capped && !off.limiter && (off.gain_db - 11.0).abs() < 1e-9 && (off.expected_lufs + 19.0).abs() < 1e-9);
    assert!(plan(&Loudness { integrated_lufs: f64::NEG_INFINITY, ..m }, &Target::PODCAST).is_none());
}

#[test]
fn cancelling_stops_the_run() {
    let t = TempDir::new("cancel");
    let s = sine(10.0, 1000.0, -30.0);
    let doc = doc_from(&t.0, &[s.clone(), s]);
    let cancel = AtomicBool::new(true);
    assert!(run(&doc, &Target::PODCAST, None, &cancel, &mut |_| {}).is_err());
}

/// Issue #38 "Done when": matched to -16 LUFS / -1 dBTP, the result is within 0.2 LU of the target
/// and its true peak is at or below -1.0 dBTP. Stricter than the tests above, on a quiet kit and on
/// a peaky one that needs the limiter.
#[test]
fn done_when_minus_16_and_minus_1_dbtp_lands_within_0_2_lu_and_peak_at_or_below_minus_1() {
    let t = TempDir::new("done38-quiet");
    let s = sine(20.0, 1000.0, -34.0);
    let doc = doc_from(&t.0, &[s.clone(), s]);
    let r = go(&doc, &Target::PODCAST);
    let after = meas(&r.edit.state);
    assert!((after.integrated_lufs + 16.0).abs() <= 0.2, "{after:?} {}", r.message);
    assert!(after.true_peak_dbtp <= -1.0, "{after:?} {}", r.message);

    let t = TempDir::new("done38-peaky");
    let s = peaky(20.0, -32.0, 0.5);
    let doc = doc_from(&t.0, &[s.clone(), s]);
    let r = go(&doc, &Target::PODCAST);
    let after = meas(&r.edit.state);
    assert!(r.limited, "{}", r.message);
    assert!((after.integrated_lufs + 16.0).abs() <= 0.2, "{after:?} {}", r.message);
    assert!(after.true_peak_dbtp <= -1.0, "{after:?} {}", r.message);
}
