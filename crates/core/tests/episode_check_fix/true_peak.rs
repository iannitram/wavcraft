//! True-peak fix range isolation, boundary handling, and merged-peak clearance.

use wavcraft_core::check::{self, Finding, Kind};
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;

use super::fixtures::{every_fault, quarter_tone};
use super::{PI_F, RATE, TempDir, apply_one, assert_same_bits, content, doc_from, frame, of_kind, rescan, store};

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

/// Asserts that a rescan reports no [`Kind::TruePeak`] findings on `channel`.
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
