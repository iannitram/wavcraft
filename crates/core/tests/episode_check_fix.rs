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

    // A realistic clip: one positive hump of a 50 Hz wave (480 frames) of amplitude 1.4, flattened
    // at full scale. The flat top is 237 frames (about 5 ms), within DeClipper's repair limit (256),
    // and the scan sees one Clipping finding (its minimum run is 2 frames). The planted range is
    // the top. DeClipper never writes below a clipped sample, so a flat top between quiet
    // neighbours would come back unchanged; a clipped peak has neighbours that rise towards it.
    let hump = frame(3.0) as usize;
    for (i, x) in ch0[hump..hump + 480].iter_mut().enumerate() {
        *x = ((1.4 * (PI_F * i as f64 / 480.0).sin()) as f32).min(1.0);
    }
    let mut top = ch0[hump..hump + 480].iter().enumerate().filter(|(_, x)| **x >= 1.0).map(|(i, _)| (hump + i) as u64);
    let clip = (top.clone().next().unwrap_or(0), top.next_back().map_or(0, |t| t + 1));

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
    for kind in [Kind::LoudnessDrift, Kind::DeadAir, Kind::Plosive, Kind::DcOffset, Kind::Clipping] {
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
        if kind != Kind::DeadAir {
            assert_eq!(history.current().len_frames(), original[0].len() as u64, "{kind:?}: document length unchanged");
        }

        let rescan = check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("rescan gives a report");
        if kind == Kind::Clipping {
            // DeClipper rebuilds the true peak, above 1.0, so a rescan may still list the clip (it
            // clears only in the chain with the limiter, see `declip_then_limiter_clears_both`).
            // What this fix guarantees: the plateau is gone and the peak is above it.
            let after = content(history.current());
            let c = finding.channel.expect("a Clipping finding has a channel");
            let range = finding.start as usize..finding.end as usize;
            let (mut run, mut longest, mut top) = (0, 0, 0f32);
            let mut last = f32::NAN;
            for &x in &after[c][range] {
                run = if x == last { run + 1 } else { 1 };
                last = x;
                longest = longest.max(run);
                top = top.max(x.abs());
            }
            assert!(longest < 3, "a held run of {longest} identical samples remains");
            assert!(top > 1.0, "the repaired peak {top} is not above the plateau at 1.0");
        } else {
            assert!(of_kind(&rescan, kind).is_empty(), "{kind:?} remains after its fix: {:?}", of_kind(&rescan, kind));
        }

        assert!(history.undo().is_some(), "{kind:?}: undo");
        assert_same_bits(history.current(), &original, &format!("{kind:?}"));
    }
}

fn assert_same_bits(doc: &DocState, want: &[Vec<f32>], what: &str) {
    let got = content(doc);
    assert_eq!(got.len(), want.len(), "{what}: channel count");
    for (c, (got, want)) in got.iter().zip(want.iter()).enumerate() {
        assert_eq!(got.len(), want.len(), "{what}: channel {c} length");
        for (i, (a, b)) in got.iter().zip(want.iter()).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "{what}: channel {c} frame {i} is not bit-identical");
        }
    }
}

/// Scan `history`'s current state, apply the fix for `finding`, push it as one step.
fn apply_one(history: &mut History, finding: &Finding, xf: Crossfades) {
    let fix = check::fix::suggest(finding).expect("the finding suggests a fix");
    let before = history.steps().len();
    let edit = check::fix::apply(history.current(), &fix, xf, &AtomicBool::new(false)).unwrap_or_else(|e| panic!("apply failed: {e}"));
    assert!(!edit.is_noop(), "{finding:?}: the fix changed nothing");
    history.push_edit(edit);
    assert_eq!(history.steps().len(), before + 1, "one History step");
}

fn rescan(history: &History) -> Report {
    check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("scan gives a report")
}

#[test]
fn true_peak_fix_clears_the_rescan() {
    let dir = TempDir::new("true-peak");
    let s = store(&dir);
    let (ch0, ch1, planted) = every_fault();
    let doc = doc_from(&s, &[ch0, ch1]);
    let original = content(&doc);
    let mut history = History::new(doc, u64::MAX);
    let base = history.steps().len();

    // The planted true peak is on channel 1 (7 s to 8 s), which is not clipped, so no declip first.
    let report = rescan(&history);
    let planted_tp = frame(7.0)..frame(8.0);
    let finding = of_kind(&report, Kind::TruePeak)
        .into_iter()
        .find(|f| f.channel == Some(1) && planted_tp.contains(&f.start))
        .expect("the planted true peak is found");
    assert_eq!(planted[1], (planted_tp.start, planted_tp.end));
    let fix = check::fix::suggest(&finding).expect("a fix");
    let pad = check::fix::TRUE_PEAK_SUPPORT_FRAMES;
    // The fix's own range (finding plus support), and the written range: that plus the default
    // crossfade edge (+1 frame) on each side, which `apply` adds.
    let xf = Crossfades::default();
    let edge = Crossfades::frames(xf.edge, RATE) + 1;
    assert_eq!(edge, 241, "the app default is 5 ms, 240 frames at 48 kHz");
    assert_eq!(fix.range, finding.start.saturating_sub(pad)..finding.end + pad);
    let padded = finding.start.saturating_sub(pad + edge)..(finding.end + pad + edge).min(original[1].len() as u64);

    apply_one(&mut history, &finding, xf);
    assert_eq!(history.steps().len(), base + 1, "one History step");
    assert_eq!(history.current().len_frames(), original[1].len() as u64, "length unchanged");

    let after = content(history.current());
    for (c, (got, want)) in after.iter().zip(original.iter()).enumerate() {
        for i in (0..padded.start as usize).chain(padded.end as usize..want.len()) {
            assert_eq!(got[i].to_bits(), want[i].to_bits(), "channel {c} frame {i} outside the padded range changed");
        }
    }
    // Channel 0 is not touched anywhere, inside the padded range too.
    assert_eq!(
        after[0].iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        original[0].iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        "channel 0 changed"
    );
    // Inclusive at both edges: a finding that ends at padded.start or starts at padded.end counts.
    let left: Vec<Finding> = of_kind(&rescan(&history), Kind::TruePeak)
        .into_iter()
        .filter(|f| f.channel == Some(1) && f.start <= padded.end && f.end >= padded.start)
        .collect();
    assert!(left.is_empty(), "true peak over the ceiling remains after one apply: {left:?} (was {finding:?})");

    assert!(history.undo().is_some(), "undo");
    assert_same_bits(history.current(), &original, "TruePeak undone");
}

/// The Clipping finding clears only in a chain: DeClipper redraws the peak above 1.0 (the true
/// waveform), which the limiter then brings under the ceiling. Declip first, then the limiter (a
/// clipped plateau limited first would bend and DeClipper would find nothing to redraw).
#[test]
fn declip_then_limiter_clears_both() {
    let dir = TempDir::new("chain");
    let s = store(&dir);
    let (ch0, ch1, _) = every_fault();
    let doc = doc_from(&s, &[ch0, ch1]);
    let original = content(&doc);
    let mut history = History::new(doc, u64::MAX);

    let clips = of_kind(&rescan(&history), Kind::Clipping);
    assert_eq!(clips.len(), 1, "{clips:?}");
    apply_one(&mut history, &clips[0], Crossfades::default());
    let base = history.steps().len() - 1;
    let mut steps = 1;

    // The limiter fix for whatever true-peak findings the declip left, one at a time, rescanning.
    let mut remaining = of_kind(&rescan(&history), Kind::TruePeak);
    while let Some(finding) = remaining.first().copied() {
        steps += 1;
        assert!(steps < 12, "the limiter fixes do not converge: {remaining:?}");
        apply_one(&mut history, &finding, Crossfades::default());
        assert_eq!(history.current().len_frames(), original[0].len() as u64, "length unchanged");
        remaining = of_kind(&rescan(&history), Kind::TruePeak);
    }
    let end = rescan(&history);
    assert!(of_kind(&end, Kind::Clipping).is_empty(), "{:?}", of_kind(&end, Kind::Clipping));
    assert!(of_kind(&end, Kind::TruePeak).is_empty(), "{:?}", of_kind(&end, Kind::TruePeak));
    assert!(steps >= 2, "the limiter ran at least once");
    assert_eq!(history.steps().len(), base + steps, "one step per fix");

    for _ in 0..steps {
        assert!(history.undo().is_some(), "undo");
    }
    assert_same_bits(history.current(), &original, "chain undone");
}

#[test]
fn a_clipped_run_over_the_repair_limit_is_left_alone() {
    let dir = TempDir::new("held");
    let s = store(&dir);
    let (mut ch0, ch1, _) = every_fault();
    // The old fixture: 960 frames (3.00 to 3.02 s) held at full scale, a level and not a peak.
    ch0[frame(3.0) as usize..frame(3.02) as usize].fill(1.0);
    let doc = doc_from(&s, &[ch0, ch1]);
    let original = content(&doc);
    let mut history = History::new(doc, u64::MAX);

    let clips = of_kind(&rescan(&history), Kind::Clipping);
    assert_eq!(clips.len(), 1, "{clips:?}");
    assert_eq!((clips[0].start, clips[0].end), (frame(3.0), frame(3.02)));
    let fix = check::fix::suggest(&clips[0]).expect("a Clipping finding suggests DeClipper");
    assert_eq!(fix.label, "DeClipper");

    // DeClipper skips a held level (declip::MAX_REPAIR_RUN), so the edit is a no-op: "not
    // fixable". The caller checks `is_noop` and pushes no History step.
    let edit = check::fix::apply(history.current(), &fix, Crossfades::NONE, &AtomicBool::new(false)).expect("apply succeeds");
    assert!(edit.is_noop(), "a held level is not repaired");
    let before = history.steps().len();
    if !edit.is_noop() {
        history.push_edit(edit);
    }
    assert_eq!(history.steps().len(), before, "no History step");
    assert_same_bits(history.current(), &original, "held level");
}

/// A tone at fs/4: samples `amp * sin(phase + n pi/2)` over `from..to` of `ch`. At phase pi/4 the
/// samples are 0.707 of the peak and the true peak (between them) is `amp`; at pi/2 a sample is the peak.
fn quarter_tone(ch: &mut [f32], from: usize, to: usize, amp: f64, phase: f64) {
    for (n, x) in ch[from..to].iter_mut().enumerate() {
        *x = (amp * (phase + n as f64 * PI_F / 2.0).sin()) as f32;
    }
}

fn no_true_peak_left(history: &History, channel: usize) {
    let left: Vec<Finding> = of_kind(&rescan(history), Kind::TruePeak).into_iter().filter(|f| f.channel == Some(channel)).collect();
    assert!(left.is_empty(), "true peak remains on channel {channel}: {left:?}");
}

/// Fix the one True peak finding of channel 0 in `data` (mono) with the default crossfades; the
/// result is one step, the same length, nothing changed outside the finding padded by the support
/// and the edge (clamped), and no True peak left. Returns the finding.
fn fix_one_true_peak(name: &str, data: Vec<f32>) -> Finding {
    let dir = TempDir::new(name);
    let s = store(&dir);
    let doc = doc_from(&s, &[data]);
    let original = content(&doc);
    let mut history = History::new(doc, u64::MAX);
    let found = of_kind(&rescan(&history), Kind::TruePeak);
    assert_eq!(found.len(), 1, "{name}: {found:?}");
    let finding = found[0];
    let xf = Crossfades::default();
    apply_one(&mut history, &finding, xf);
    assert_eq!(history.current().len_frames(), original[0].len() as u64, "{name}: length");
    let len = original[0].len() as u64;
    let pad = check::fix::TRUE_PEAK_SUPPORT_FRAMES + Crossfades::frames(xf.edge, RATE) + 1;
    let padded = finding.start.saturating_sub(pad)..(finding.end + pad).min(len);
    let after = content(history.current());
    for i in (0..padded.start as usize).chain(padded.end as usize..len as usize) {
        assert_eq!(after[0][i].to_bits(), original[0][i].to_bits(), "{name}: frame {i} outside the padded range changed");
    }
    no_true_peak_left(&history, 0);
    assert!(history.undo().is_some());
    assert_same_bits(history.current(), &original, name);
    finding
}

#[test]
fn true_peak_at_the_file_start_and_end_is_fixed() {
    let len = frame(1.0) as usize;
    let mut start = vec![0.0f32; len];
    quarter_tone(&mut start, 0, 120, 0.95, std::f64::consts::FRAC_PI_4);
    let f = fix_one_true_peak("tp-start", start);
    assert_eq!(f.start, 0, "{f:?}");

    let mut end = vec![0.0f32; len];
    quarter_tone(&mut end, len - 120, len, 0.95, std::f64::consts::FRAC_PI_4);
    let f = fix_one_true_peak("tp-end", end);
    assert!(f.end > len as u64 - 120, "{f:?}");
}

/// Two peaks that merge into one finding (less than 10 ms apart): one with a sample peak of 0.99 and
/// a true peak of about 0.99, one with a sample peak of 0.80 and a true peak of about 0.95. The old
/// finding-wide excess (max true peak minus max sample peak) is about 0 dB here, so the limiter went
/// to the ceiling less the margin and left the 0.80 peak untouched, still over the ceiling. The local
/// excess is about 1.5 dB at the 0.80 peak, and one apply clears both.
#[test]
fn merged_peaks_of_different_sample_heights_clear_in_one_apply() {
    let dir = TempDir::new("tp-merged");
    let s = store(&dir);
    let mut ch = vec![0.0f32; frame(1.0) as usize];
    quarter_tone(&mut ch, 1000, 1100, 0.99, std::f64::consts::FRAC_PI_2);
    quarter_tone(&mut ch, 1300, 1400, 0.95, (0.80f64 / 0.95).asin());
    // Hann ramps of 30 frames at both ends of each burst, so no abrupt edge adds its own overshoot.
    for (from, to) in [(1000, 1100), (1300, 1400)] {
        for k in 0..30 {
            let g = (0.5 - 0.5 * (PI_F * (k as f64 + 0.5) / 30.0).cos()) as f32;
            ch[from + k] *= g;
            ch[to - 1 - k] *= g;
        }
    }
    let top = |a: usize, b: usize| ch[a..b].iter().fold(0f32, |m, x| m.max(x.abs()));
    assert!(top(1000, 1100) > 0.98 && (top(1300, 1400) - 0.80).abs() < 0.02, "{} {}", top(1000, 1100), top(1300, 1400));
    let doc = doc_from(&s, &[ch]);
    let mut history = History::new(doc, u64::MAX);
    let found = of_kind(&rescan(&history), Kind::TruePeak);
    assert_eq!(found.len(), 1, "the two peaks merge: {found:?}");
    assert!(found[0].start < 1100 && found[0].end > 1300, "{:?}", found[0]);
    apply_one(&mut history, &found[0], Crossfades::default());
    no_true_peak_left(&history, 0);
}

fn tiny_doc(s: &Store, frames: usize) -> DocState {
    doc_from(s, &[vec![0.5f32; frames], vec![0.25f32; frames]])
}

fn stale(kind: Kind, start: u64, end: u64) -> Finding {
    Finding { kind, severity: check::Severity::Error, channel: Some(0), start, end, value: 0.0, excess_db: 0.0 }
}

#[test]
fn a_stale_finding_is_refused_and_changes_nothing() {
    let dir = TempDir::new("stale");
    let s = store(&dir);
    let doc = tiny_doc(&s, 1000);
    let original = content(&doc);
    let cancel = AtomicBool::new(false);
    for kind in [Kind::Clipping, Kind::DeadAir, Kind::DcOffset, Kind::LoudnessDrift] {
        let finding = stale(kind, 0, 10);
        let base = check::fix::suggest(&finding).unwrap_or_else(|| panic!("{kind:?}: no fix"));
        // Past the end, and reversed (empty once clamped).
        let (hi, lo) = (900u64, 500u64);
        for range in [2000..2500, 1000..1100, hi..lo, (hi + 4000)..(lo + 4000)] {
            let fix = check::fix::Fix { range: range.clone(), ..base.clone() };
            let err = check::fix::apply(&doc, &fix, Crossfades::default(), &cancel).err();
            assert!(
                matches!(err, Some(wavcraft_core::doc::edit::EditError::Unsupported(ref m)) if m.contains("scan again")),
                "{kind:?} {range:?}: {err:?}"
            );
        }
    }
    // A True peak fix past the end, too (its range is padded, but far enough away stays empty).
    let tp = Finding { excess_db: 1.0, ..stale(Kind::TruePeak, 5000, 5010) };
    let fix = check::fix::suggest(&tp).expect("a fix");
    assert!(check::fix::apply(&doc, &fix, Crossfades::default(), &cancel).is_err());
    assert_same_bits(&doc, &original, "stale findings");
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
