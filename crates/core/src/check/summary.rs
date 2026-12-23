//! The Episode Check summary (K5): the lines the check panel shows under a run, built from the
//! document's loudness, its channel count and the scan [`Report`].
//!
//! Pure: it reads the numbers it is given and formats them. It measures nothing and changes no
//! document.

use super::Report;
use crate::loudness::Loudness;
use crate::match_loudness::Target;
use crate::mp3_options::Mp3Options;

/// Integrated loudness target for stereo and wider, LUFS.
pub const TARGET_STEREO_LUFS: f64 = -16.0;
/// Integrated loudness target for mono, LUFS.
pub const TARGET_MONO_LUFS: f64 = -19.0;

/// The integrated loudness target for `channels` channels: -16 LUFS for two or more, -19 LUFS
/// for mono.
pub fn target_lufs(channels: usize) -> f64 {
    if channels >= 2 { TARGET_STEREO_LUFS } else { TARGET_MONO_LUFS }
}

/// What the check panel shows for a run.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    /// Gated integrated loudness, LUFS.
    pub integrated_lufs: f64,
    /// The target for the channel count, LUFS (see [`target_lufs`]).
    pub target_lufs: f64,
    /// Highest 4x-oversampled peak, dBTP.
    pub true_peak_dbtp: f64,
    /// Findings in the report.
    pub findings_left: usize,
    /// The document has changed since the report was made.
    pub stale: bool,
    /// The text lines, in order: integrated loudness against its target, true peak, findings
    /// left.
    pub lines: Vec<String>,
}

impl Summary {
    /// Builds the summary from the document's `loudness`, its `channels` count and the scan
    /// `report`. A report that was truncated counts only the findings it kept.
    pub fn new(loudness: &Loudness, channels: usize, report: &Report) -> Self {
        let target_lufs = target_lufs(channels);
        let findings_left = report.findings.len();
        let lines = vec![
            format!("Integrated loudness: {} LUFS (target {target_lufs:.1})", level(loudness.integrated_lufs)),
            format!("True peak: {} dBTP", level(loudness.true_peak_dbtp)),
            format!("Findings left: {findings_left}"),
        ];
        Self { integrated_lufs: loudness.integrated_lufs, target_lufs, true_peak_dbtp: loudness.true_peak_dbtp, findings_left, stale: false, lines }
    }

    /// Marks a report made before the document last changed: it cannot say Ready.
    pub fn with_stale(mut self, stale: bool) -> Self {
        self.stale = stale;
        self
    }

    /// Whether the episode can go out: a report that is not stale, no finding left, the integrated loudness within Match
    /// Loudness's tolerance of the target, and the true peak at or under its ceiling.
    pub fn ready(&self) -> bool {
        let limits = Target::PODCAST;
        !self.stale
            && self.findings_left == 0
            && (self.integrated_lufs - self.target_lufs).abs() <= limits.tolerance_lu
            && self.true_peak_dbtp <= limits.max_true_peak_dbtp
    }

    /// Appends the Save As MP3 settings line for `options` and the document's `channels` count (K5.4).
    pub fn with_mp3(mut self, options: Mp3Options, channels: usize) -> Self {
        let mode = if options.mono || channels == 1 { "mono" } else { "stereo" };
        self.lines.push(format!("Save As MP3: {} kbps CBR {mode}", options.bitrate_kbps));
        self
    }

    /// Formats the `CHECK summary` control-channel reply (K5.3 + K5.4).
    pub fn control_line(&self, options: Mp3Options, channels: usize) -> String {
        format!(
            "OK lufs={} target={:.1} peak={} left={} mp3={}",
            level(self.integrated_lufs),
            self.target_lufs,
            level(self.true_peak_dbtp),
            self.findings_left,
            mp3_spec(options, channels),
        )
    }
}

/// Compact token describing the MP3 save settings for `CHECK summary` (e.g. `192kbps_CBR_stereo`).
pub fn mp3_spec(options: Mp3Options, channels: usize) -> String {
    let mode = if options.mono || channels == 1 { "mono" } else { "stereo" };
    format!("{}kbps_CBR_{mode}", options.bitrate_kbps)
}

/// One decimal place, or `-inf` for silence (and anything else that is not finite).
fn level(v: f64) -> String {
    if v.is_finite() { format!("{v:.1}") } else { "-inf".to_string() }
}

#[cfg(test)]
mod tests {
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
}
