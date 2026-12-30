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
mod tests;
