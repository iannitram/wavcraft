//! Unit tests for the Episode Check findings list.

use super::*;
use crate::check::Finding;

#[test]
fn pin_x_maps_frame_to_pixel() {
    assert_eq!(pin_x(0, 1000, 200), 0);
    assert_eq!(pin_x(500, 1000, 200), 100);
    assert_eq!(pin_x(999, 1000, 200), 199);
    assert_eq!(pin_x(5000, 1000, 200), 199);
    assert_eq!(pin_x(0, 0, 200), 0);
    assert_eq!(pin_x(0, 1000, 0), 0);
}

fn finding(kind: Kind, severity: Severity, start: u64, end: u64) -> Finding {
    Finding { kind, severity, channel: Some(0), start, end, value: 0.0, excess_db: 0.0 }
}

fn report(findings: Vec<Finding>) -> Report {
    Report { findings, truncated: false }
}

#[test]
fn row_range_is_exactly_the_finding() {
    let r = report(vec![finding(Kind::Clipping, Severity::Error, 144_000, 144_480)]);
    let got = rows(&r, 48_000);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].range, 144_000..144_480);
    assert_eq!(got[0].range, r.findings[0].start..r.findings[0].end);
    assert_eq!(got[0].kind, "Clipping");
    assert_eq!(got[0].time, "0:03.000");
    assert_eq!(got[0].severity, "Error");
}

#[test]
fn labels_for_every_kind() {
    assert_eq!(kind_label(Kind::Clipping), "Clipping");
    assert_eq!(kind_label(Kind::TruePeak), "True peak");
    assert_eq!(kind_label(Kind::DcOffset), "DC offset");
    assert_eq!(kind_label(Kind::DeadAir), "Dead air");
    assert_eq!(kind_label(Kind::LoudnessDrift), "Loudness drift");
    assert_eq!(kind_label(Kind::MainsHum), "Mains hum");
    assert_eq!(kind_label(Kind::Plosive), "Plosive");
    assert_eq!(severity_label(Severity::Warning), "Warning");
    assert_eq!(severity_label(Severity::Error), "Error");
}

#[test]
fn time_of_frame_144000_at_48k_is_0_03_000() {
    assert_eq!(time_text(144_000, 48_000), "0:03.000");
}

#[test]
fn a_delete_fix_shifts_later_rows() {
    let r = report(vec![
        finding(Kind::Clipping, Severity::Error, 100_000, 100_480),
        finding(Kind::DeadAir, Severity::Warning, 768_000, 936_000),
        finding(Kind::Plosive, Severity::Warning, 2_000_000, 2_000_480),
    ]);
    let after = after_fix(&r, 1, 768_000..936_000);
    assert_eq!(after.findings.len(), 2);
    assert_eq!(after.findings.iter().map(|f| f.start).collect::<Vec<_>>(), vec![100_000, 1_832_000]);
    assert_eq!(after.findings.iter().map(|f| f.start..f.end).collect::<Vec<_>>(), vec![100_000..100_480, 1_832_000..1_832_480]);
    assert_eq!(after.findings[1].kind, Kind::Plosive);
    // The input is unchanged.
    assert_eq!(r.findings.len(), 3);
    assert_eq!(r.findings[2].start, 2_000_000);
}

#[test]
fn next_and_previous_wrap() {
    let r = report(vec![
        finding(Kind::Clipping, Severity::Error, 100, 110),
        finding(Kind::TruePeak, Severity::Error, 200, 210),
        finding(Kind::Plosive, Severity::Warning, 300, 310),
    ]);
    assert_eq!(next_after(&r, 0), Some(0));
    assert_eq!(next_after(&r, 100), Some(1));
    assert_eq!(next_after(&r, 250), Some(2));
    assert_eq!(next_after(&r, 300), Some(0));
    assert_eq!(prev_before(&r, 0), Some(2));
    assert_eq!(prev_before(&r, 100), Some(2));
    assert_eq!(prev_before(&r, 250), Some(1));
    assert_eq!(prev_before(&r, 300), Some(1));
    assert_eq!(prev_before(&r, 301), Some(2));

    let empty = report(Vec::new());
    assert_eq!(next_after(&empty, 0), None);
    assert_eq!(prev_before(&empty, 0), None);
}
