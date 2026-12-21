//! Clean-speech baseline, four planted faults (clipping, true peak, DC, dead air), and chunk joins.

use wavcraft_core::check::{Finding, Kind, Severity};

use super::{assert_near, clean, frame, scan};

#[test]
fn clean_speech_reports_nothing() {
    let (ch0, ch1) = clean();
    let report = scan(&ch0, &ch1);
    assert!(!report.truncated);
    assert!(report.findings.is_empty(), "clean speech reported {:?}", report.findings);
}

/// The clean signal with the four planted faults of [`each_planted_fault_is_reported_within_50_ms`]:
/// clipping at 3.0 s, true peak at 7.0 s, DC at 12.0 s, dead air at 16.0 s. Also returns their
/// ranges in that order.
pub(crate) fn planted() -> (Vec<f32>, Vec<f32>, [(u64, u64); 4]) {
    let (mut ch0, mut ch1) = clean();

    // Clipping on channel 0: 20 ms of full scale at 3.0 s.
    let clip = (frame(3.0), frame(3.02));
    ch0[clip.0 as usize..clip.1 as usize].fill(1.0);

    // True peak on channel 1: 1 s of a quarter-rate sine at 0.95 with a 45 degree phase.
    // Its samples peak at 0.67, below the sample-peak clip level, but its true peak is 0.95,
    // over -1 dBTP (0.891).
    let tp = (frame(7.0), frame(8.0));
    for n in tp.0..tp.1 {
        let phase = std::f64::consts::FRAC_PI_4 + (n as f64) * std::f64::consts::FRAC_PI_2;
        ch1[n as usize] = (0.95 * phase.sin()) as f32;
    }

    // DC offset on channel 0: +0.1 for 2 s from 12.0 s.
    let dc = (frame(12.0), frame(14.0));
    for x in &mut ch0[dc.0 as usize..dc.1 as usize] {
        *x += 0.1;
    }

    // Dead air on both channels: 3.5 s of digital silence from 16.0 s.
    let dead = (frame(16.0), frame(19.5));
    ch0[dead.0 as usize..dead.1 as usize].fill(0.0);
    ch1[dead.0 as usize..dead.1 as usize].fill(0.0);
    (ch0, ch1, [clip, tp, dc, dead])
}

#[test]
fn each_planted_fault_is_reported_within_50_ms() {
    let (ch0, ch1, [clip, tp, dc, dead]) = planted();
    let report = scan(&ch0, &ch1);
    assert!(!report.truncated);

    // A clipped run is also over the true peak ceiling, so channel 0 gets a true peak finding
    // over the clip as well. That overlap is expected; the detectors stay independent.
    let overlaps_clip = report.findings.iter().any(|x| x.kind == Kind::TruePeak && x.channel == Some(0) && x.start < clip.1 && x.end > clip.0);
    assert!(overlaps_clip, "the clipped run should also be over the true peak ceiling");

    let f: Vec<Finding> = report.findings.iter().filter(|x| !(x.kind == Kind::TruePeak && x.channel == Some(0))).copied().collect();
    assert_eq!(f.len(), 4, "expected one finding per planted fault, got {f:?}");

    let by_kind = |k: Kind| -> Finding {
        let hits: Vec<&Finding> = f.iter().filter(|x| x.kind == k).collect();
        assert_eq!(hits.len(), 1, "{k:?}: {hits:?}");
        *hits[0]
    };

    let c = by_kind(Kind::Clipping);
    assert_eq!((c.channel, c.severity), (Some(0), Severity::Error));
    assert_near("clipping start", c.start, clip.0);
    assert_near("clipping end", c.end, clip.1);

    let t = by_kind(Kind::TruePeak);
    assert_eq!((t.channel, t.severity), (Some(1), Severity::Error));
    assert_near("true peak start", t.start, tp.0);
    assert_near("true peak end", t.end, tp.1);
    assert!(t.value > -1.0, "true peak value {} dBTP should be over the ceiling", t.value);

    let d = by_kind(Kind::DcOffset);
    assert_eq!((d.channel, d.severity), (Some(0), Severity::Warning));
    assert_near("DC start", d.start, dc.0);
    assert_near("DC end", d.end, dc.1);
    assert!((d.value - 0.1).abs() < 0.02, "DC mean {} should be near 0.1", d.value);

    let a = by_kind(Kind::DeadAir);
    assert_eq!((a.channel, a.severity), (None, Severity::Warning));
    assert_near("dead air start", a.start, dead.0);
    assert_near("dead air end", a.end, dead.1);
}

#[test]
fn runs_crossing_chunk_joins_come_out_whole() {
    // 5 s of digital silence on channel 1, and on channel 0 a 16-sample full-scale run that
    // straddles the join at frame 65,536 (the scan's first chunk boundary).
    let total = frame(5.0) as usize;
    let mut ch0 = vec![0f32; total];
    let ch1 = vec![0f32; total];
    let clip = (65_530usize, 65_546usize);
    ch0[clip.0..clip.1].fill(1.0);

    let report = scan(&ch0, &ch1);
    assert!(!report.truncated);

    let clipping: Vec<&Finding> = report.findings.iter().filter(|f| f.kind == Kind::Clipping).collect();
    assert_eq!(clipping.len(), 1, "{clipping:?}");
    assert_eq!((clipping[0].start, clipping[0].end, clipping[0].channel), (clip.0 as u64, clip.1 as u64, Some(0)));

    // The silence runs from the end of the clip to the end of the file, across two more joins.
    let dead: Vec<&Finding> = report.findings.iter().filter(|f| f.kind == Kind::DeadAir).collect();
    assert_eq!(dead.len(), 1, "{dead:?}");
    assert_eq!((dead[0].start, dead[0].end), (clip.1 as u64, total as u64));

    // Nothing else: the 1.0 samples are over the true peak ceiling too, but in one stretch.
    for f in &report.findings {
        assert!(matches!(f.kind, Kind::Clipping | Kind::TruePeak | Kind::DeadAir), "unexpected {f:?}");
    }
    let tp: Vec<&Finding> = report.findings.iter().filter(|f| f.kind == Kind::TruePeak).collect();
    assert!(tp.len() <= 1, "true peak split into {tp:?}");
}
