//! K4.4: applying a suggested fix runs it on the finding's range and channels as one undoable
//! History step. A rescan no longer reports that kind, and undo restores every sample bit for bit.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use wavcraft_core::check::{self, Finding, Kind, Report};
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::noise;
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
    for kind in [Kind::LoudnessDrift, Kind::DeadAir, Kind::Plosive, Kind::DcOffset, Kind::TruePeak, Kind::Clipping] {
        let (ch0, ch1, _) = every_fault();
        let doc = doc_from(&s, &[ch0, ch1]);
        let original = content(&doc);
        let mut history = History::new(doc, u64::MAX);

        let report = check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("scan gives a report");
        let mut findings = of_kind(&report, kind);
        if kind == Kind::TruePeak {
            // The planted clip (ch 0, 3 s) is a full-scale plateau and is also a true-peak over;
            // the planted true peak is the one on channel 1.
            findings.retain(|f| f.channel == Some(1));
        }
        assert_eq!(findings.len(), 1, "{kind:?}: {findings:?}");
        let finding = findings[0];
        let fix = check::fix::suggest(&finding).expect("the finding suggests a fix");

        let before = history.steps().len();
        let edit = check::fix::apply(history.current(), &fix, Crossfades::NONE, &AtomicBool::new(false))
            .unwrap_or_else(|e| panic!("{kind:?}: apply failed: {e}"));
        history.push_edit(edit);
        assert_eq!(history.steps().len(), before + 1, "{kind:?}: one History step");
        if kind != Kind::DeadAir {
            assert_eq!(history.current().len_frames(), original[0].len() as u64, "{kind:?}: document length unchanged");
        }
        if kind == Kind::TruePeak {
            // No frame outside the finding's own range may change (none silenced, none lost).
            let after = content(history.current());
            let (start, end) = (finding.start as usize, finding.end as usize);
            for (c, (got, want)) in after.iter().zip(original.iter()).enumerate() {
                for i in (0..start).chain(end..want.len()) {
                    assert_eq!(got[i].to_bits(), want[i].to_bits(), "TruePeak: channel {c} frame {i} outside the finding changed");
                }
            }
        }

        let rescan = check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("rescan gives a report");
        let left: Vec<_> = of_kind(&rescan, kind).into_iter().filter(|f| kind != Kind::TruePeak || f.channel == Some(1)).collect();
        assert!(left.is_empty(), "{kind:?} remains after its fix: {left:?}");

        assert!(history.undo().is_some(), "{kind:?}: undo");
        assert_same_bits(history.current(), &original, &format!("{kind:?}"));
    }
}

/// Assert that `doc` holds exactly the samples in `want`, bit for bit, after undo.
fn assert_same_bits(doc: &DocState, want: &[Vec<f32>], label: &str) {
    let got = content(doc);
    assert_eq!(got.len(), want.len(), "{label}: channel count");
    for (c, (got, want)) in got.iter().zip(want.iter()).enumerate() {
        assert_eq!(got.len(), want.len(), "{label}: channel {c} length");
        for (i, (a, b)) in got.iter().zip(want.iter()).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "{label}: channel {c} frame {i} is not bit-identical after undo");
        }
    }
}

/// Mains hum is one fix: Noise Reduction, which captures its own noise print first. The hum is the
/// 50 Hz one `every_fault` plants on channel 0 from 30 s to 40 s (a 60 Hz variant would be
/// `add_hum(.., 60.0, ..)` on a separate signal; none is planted here). The print is cleared
/// first, so the test passes only if apply captures one itself. This is the only test in this
/// binary that touches the session's noise print.
#[test]
fn hum_fix_is_one_step_and_undo_is_bit_identical() {
    noise::clear();
    let dir = TempDir::new("hum");
    let s = store(&dir);
    let (ch0, ch1, _) = every_fault();
    let doc = doc_from(&s, &[ch0, ch1]);
    let original = content(&doc);
    let mut history = History::new(doc, u64::MAX);

    let report = check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("scan gives a report");
    let findings = of_kind(&report, Kind::MainsHum);
    assert_eq!(findings.len(), 1, "one mains hum finding: {findings:?}");
    let fix = check::fix::suggest(&findings[0]).expect("the finding suggests a fix");

    let before = history.steps().len();
    let edit =
        check::fix::apply(history.current(), &fix, Crossfades::NONE, &AtomicBool::new(false)).unwrap_or_else(|e| panic!("hum: apply failed: {e}"));
    history.push_edit(edit);
    assert_eq!(history.steps().len(), before + 1, "hum: one History step");
    assert!(noise::current().is_some(), "apply captured a noise print");

    let rescan = check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("rescan gives a report");
    assert!(of_kind(&rescan, Kind::MainsHum).is_empty(), "hum remains after its fix: {:?}", of_kind(&rescan, Kind::MainsHum));

    assert!(history.undo().is_some(), "hum: undo");
    assert_same_bits(history.current(), &original, "hum");
}
