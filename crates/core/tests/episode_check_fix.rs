//! K4.4: applying a suggested fix runs it on the finding's range and channels as one undoable
//! History step. A rescan no longer reports that kind, and undo restores every sample bit for bit.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use wavcraft_core::check::{self, Finding, Kind, Report};
use wavcraft_core::doc::edit::{Crossfades, EditError};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

const RATE: u32 = 48_000;
const LONG: f64 = 240.0;
const PI_F: f64 = std::f64::consts::PI;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-check-fix-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn frame(seconds: f64) -> u64 {
    (seconds * f64::from(RATE)).round() as u64
}

fn store(dir: &TempDir) -> Store {
    Store::create_with(&dir.0, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap()
}

fn doc_from(s: &Store, data: &[Vec<f32>]) -> DocState {
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

fn content(doc: &DocState) -> Vec<Vec<f32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// A speech-like channel: a harmonic voice in 1.5 s phrases with 0.5 s gaps. The gaps hold a
/// noise floor of about -50 dBFS (peaks at 0.003), so no stretch of the clean signal is quiet
/// enough, for long enough, to be dead air. Voice peaks stay near 0.35.
fn speechlike_for(seed: u32, f0: f64, seconds: f64, gap: f64) -> Vec<f32> {
    let mut lcg = seed;
    let total = frame(seconds) as usize;
    (0..total)
        .map(|n| {
            lcg = lcg.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (f64::from(lcg >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0) * 0.003;
            let t = n as f64 / f64::from(RATE);
            let phrase = t % 2.0;
            if phrase >= 2.0 - gap {
                return noise as f32;
            }
            let swing = if gap == 0.0 { 0.2 } else { 0.5 };
            let envelope = (1.0 - swing) - swing * (2.0 * PI_F * phrase / (2.0 - gap)).cos();
            // The pitch swings 15 Hz around f0 at 0.7 Hz; this is the phase that gives that pitch.
            let phase = 2.0 * PI_F * f0 * t - 15.0 / 0.7 * (2.0 * PI_F * 0.7 * t).cos();
            let voice: f64 = (1..=8).map(|k| (f64::from(k) * phase).sin() / f64::from(k)).sum();
            (envelope * 0.12 * voice + noise) as f32
        })
        .collect()
}

fn long_clean() -> (Vec<f32>, Vec<f32>) {
    (speechlike_for(1, 120.0, LONG, 0.0), speechlike_for(2, 150.0, LONG, 0.0))
}

fn of_kind(report: &Report, kind: Kind) -> Vec<Finding> {
    report.findings.iter().filter(|f| f.kind == kind).copied().collect()
}

/// Add mains hum (the fundamental and harmonics 2x to 5x) to `ch` from `from` to `to` seconds.
fn add_hum(ch: &mut [f32], hz: f64, from: f64, to: f64) {
    let first = frame(from) as usize;
    for (i, x) in ch[first..frame(to) as usize].iter_mut().enumerate() {
        let t = (first + i) as f64 / f64::from(RATE);
        let hum: f64 = (1..=5).map(|k| (if k == 1 { 0.02 } else { 0.01 }) * (2.0 * PI_F * hz * f64::from(k) * t).sin()).sum();
        *x += hum as f32;
    }
}

/// Overwrite `ch` from `from` to `to` seconds with the noise floor of [`speechlike_for`]: uniform
/// noise at 0.003, from `seed`.
fn set_noise_floor(ch: &mut [f32], seed: u32, from: f64, to: f64) {
    let mut lcg = seed;
    for x in &mut ch[frame(from) as usize..frame(to) as usize] {
        lcg = lcg.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *x = ((f64::from(lcg >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0) * 0.003) as f32;
    }
}

/// The 240 s two-channel signal with all seven faults at fixed times (K2.3). Returns their planted
/// ranges in frames, in this order: clipping, true peak, DC, dead air, hum, drift, plosive.
fn every_fault() -> (Vec<f32>, Vec<f32>, [(u64, u64); 7]) {
    let (mut ch0, mut ch1) = long_clean();

    let clip = (frame(3.0), frame(3.02));
    ch0[clip.0 as usize..clip.1 as usize].fill(1.0);

    let tp = (frame(7.0), frame(8.0));
    for n in tp.0..tp.1 {
        let phase = std::f64::consts::FRAC_PI_4 + (n as f64) * std::f64::consts::FRAC_PI_2;
        ch1[n as usize] = (0.95 * phase.sin()) as f32;
    }

    let dc = (frame(12.0), frame(14.0));
    for x in &mut ch0[dc.0 as usize..dc.1 as usize] {
        *x += 0.1;
    }

    let dead = (frame(16.0), frame(19.5));
    ch0[dead.0 as usize..dead.1 as usize].fill(0.0);
    ch1[dead.0 as usize..dead.1 as usize].fill(0.0);

    let hum = (frame(30.0), frame(40.0));
    add_hum(&mut ch0, 50.0, 30.0, 40.0);

    let drift = (frame(101.0), frame(113.0));
    for ch in [&mut ch0, &mut ch1] {
        for x in &mut ch[drift.0 as usize..drift.1 as usize] {
            *x *= 2.818_383;
        }
    }

    set_noise_floor(&mut ch0, 3, 65.5, 66.0);
    let plosive = (frame(65.55), frame(65.63));
    for n in 0..plosive.1 - plosive.0 {
        let t = n as f64 / f64::from(RATE);
        ch0[(plosive.0 + n) as usize] += (0.3 * (-t / 0.025).exp() * (2.0 * PI_F * 40.0 * t).sin()) as f32;
    }
    (ch0, ch1, [clip, tp, dc, dead, hum, drift, plosive])
}

#[test]
fn each_fix_is_one_step_and_undo_is_bit_identical() {
    let dir = TempDir::new("apply");
    let s = store(&dir);
    for kind in [Kind::LoudnessDrift, Kind::DeadAir, Kind::Plosive, Kind::DcOffset] {
        let (ch0, ch1, _) = every_fault();
        let doc = doc_from(&s, &[ch0, ch1]);
        let original = content(&doc);
        let mut history = History::new(doc, u64::MAX);

        let report = check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("scan gives a report");
        let findings = of_kind(&report, kind);
        assert_eq!(findings.len(), 1, "{kind:?}: {findings:?}");
        let finding = findings[0];
        let fix = check::fix::suggest(&finding).expect("the finding suggests a fix");
        assert!(check::fix::suggest(&finding).is_some());

        let before = history.steps().len();
        let edit = check::fix::apply(history.current(), &fix, Crossfades::NONE, &AtomicBool::new(false))
            .unwrap_or_else(|e| panic!("{kind:?}: apply failed: {e}"));
        history.push_edit(edit);
        assert_eq!(history.steps().len(), before + 1, "{kind:?}: one History step");

        let rescan = check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("rescan gives a report");
        assert!(of_kind(&rescan, kind).is_empty(), "{kind:?} remains after its fix: {:?}", of_kind(&rescan, kind));

        assert!(history.undo().is_some(), "{kind:?}: undo");
        let undone = content(history.current());
        assert_eq!(undone.len(), original.len(), "{kind:?}: channel count");
        for (c, (got, want)) in undone.iter().zip(original.iter()).enumerate() {
            assert_eq!(got.len(), want.len(), "{kind:?}: channel {c} length");
            for (i, (a, b)) in got.iter().zip(want.iter()).enumerate() {
                assert_eq!(a.to_bits(), b.to_bits(), "{kind:?}: channel {c} frame {i} is not bit-identical after undo");
            }
        }
    }
}

/// A Delete cannot be stopped part way, so `apply_with_progress` checks the cancel flag again
/// after it. This test sets the flag from the progress callback at the 0.5 stage, which fires just
/// before the delete: the delete itself runs to the end, and the flag is read only after it, so
/// the cancel lands after the delete has completed and before the result is returned.
#[test]
fn a_cancel_after_a_delete_is_cancelled_pushes_no_step_and_changes_no_sample() {
    let dir = TempDir::new("cancel-after-delete");
    let s = store(&dir);
    let (ch0, ch1, _) = every_fault();
    let doc = doc_from(&s, &[ch0, ch1]);
    let original = content(&doc);
    let history = History::new(doc, u64::MAX);

    let report = check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("scan gives a report");
    let findings = of_kind(&report, Kind::DeadAir);
    assert_eq!(findings.len(), 1, "{findings:?}");
    let fix = check::fix::suggest(&findings[0]).expect("dead air suggests a fix");
    assert_eq!(fix.operation, check::fix::Operation::Delete);

    let before = history.steps().len();
    let cancel = AtomicBool::new(false);
    let mut stages = Vec::new();
    let edit = check::fix::apply_with_progress(history.current(), &fix, Crossfades::NONE, &cancel, &mut |p| {
        stages.push(p);
        if p == 0.5 {
            // The delete has not run yet; it will, and the flag is only read after it.
            cancel.store(true, Ordering::Relaxed);
        }
    });
    // Catches: a missing post-delete cancel check, which would return the delete's edit instead.
    assert!(matches!(edit, Err(EditError::Cancelled)), "{edit:?}");
    assert_eq!(stages, vec![0.0, 0.5], "the run stopped after the delete, before progress 1.0");
    // Catches: a cancelled Delete that still pushes its History step.
    assert_eq!(history.steps().len(), before, "a cancelled fix pushes no step");
    // Catches: a cancelled Delete that changed the audio anyway.
    let after = content(history.current());
    assert_eq!(after.len(), original.len(), "channel count");
    for (c, (got, want)) in after.iter().zip(original.iter()).enumerate() {
        assert_eq!(got.len(), want.len(), "channel {c} length");
        for (i, (a, b)) in got.iter().zip(want.iter()).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "channel {c} frame {i} is not bit-identical after a cancelled delete");
        }
    }
    // The findings list a rescan would give is unchanged: the dead air is still there to fix.
    let rescan = check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("rescan gives a report");
    assert_eq!(of_kind(&rescan, Kind::DeadAir).len(), 1, "the dead air is still found");
}
