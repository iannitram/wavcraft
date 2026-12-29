//! Unit tests for the Episode Check summary formatter.

use super::*;
use crate::check::{Finding, Kind, Severity};

fn loudness(integrated_lufs: f64, true_peak_dbtp: f64) -> Loudness {
    Loudness { frames: 48_000, integrated_lufs, range_lu: 4.0, true_peak_dbtp, sample_peak_dbfs: -1.5, max_momentary_lufs: -14.0 }
}

fn finding() -> Finding {
    Finding { kind: Kind::Clipping, severity: Severity::Error, channel: Some(0), start: 0, end: 8, value: 1.0, excess_db: 0.0 }
}

#[test]
fn target_is_minus_16_stereo_minus_19_mono() {
    assert_eq!(target_lufs(2), -16.0);
    assert_eq!(target_lufs(6), -16.0);
    assert_eq!(target_lufs(1), -19.0);
}

#[test]
fn lines_are_exact() {
    let report = Report { findings: vec![finding(), finding()], truncated: false };
    let summary = Summary::new(&loudness(-16.3, -1.4), 2, &report);
    assert_eq!(
        summary.lines,
        vec!["Integrated loudness: -16.3 LUFS (target -16.0)".to_string(), "True peak: -1.4 dBTP".to_string(), "Findings left: 2".to_string(),]
    );
    assert_eq!(summary.findings_left, 2);
    assert_eq!(summary.target_lufs, -16.0);
}

#[test]
fn ready_needs_no_findings_the_loudness_on_target_and_the_peak_under_the_ceiling() {
    let clean = Report { findings: vec![], truncated: false };
    let ready = |lufs, peak, channels, report: &Report| Summary::new(&loudness(lufs, peak), channels, report).ready();
    assert!(ready(-16.0, -1.0, 2, &clean));
    assert!(ready(-16.5, -3.0, 2, &clean), "the tolerance's edge passes");
    assert!(ready(-19.4, -3.0, 1, &clean), "mono is judged against its own target");
    assert!(!ready(-13.0, -3.0, 2, &clean), "too loud");
    assert!(!ready(-16.6, -3.0, 2, &clean), "too quiet");
    assert!(!ready(-16.0, -0.9, 2, &clean), "peak over the ceiling");
    assert!(!ready(f64::NEG_INFINITY, f64::NEG_INFINITY, 2, &clean), "silence");
    let one = Report { findings: vec![finding()], truncated: false };
    assert!(!ready(-16.0, -3.0, 2, &one), "a finding left");
    assert!(!Summary::new(&loudness(-16.0, -3.0), 2, &clean).with_stale(true).ready(), "a stale report");
}

#[test]
fn mp3_line_and_control_line_reflect_options_and_channels() {
    let report = Report { findings: vec![], truncated: false };
    let summary = Summary::new(&loudness(-20.0, -17.0), 2, &report).with_mp3(Mp3Options::default(), 2);
    assert_eq!(summary.lines.last().map(String::as_str), Some("Save As MP3: 192 kbps CBR stereo"));
    assert_eq!(summary.control_line(Mp3Options::default(), 2), "OK lufs=-20.0 target=-16.0 peak=-17.0 left=0 mp3=192kbps_CBR_stereo");
    let mono_opts = Mp3Options { bitrate_kbps: 128, mono: true };
    assert_eq!(summary.control_line(mono_opts, 2), "OK lufs=-20.0 target=-16.0 peak=-17.0 left=0 mp3=128kbps_CBR_mono");
    let mono_summary = Summary::new(&loudness(-19.0, -16.0), 1, &report);
    assert_eq!(mono_summary.control_line(Mp3Options::default(), 1), "OK lufs=-19.0 target=-19.0 peak=-16.0 left=0 mp3=192kbps_CBR_mono");
}
