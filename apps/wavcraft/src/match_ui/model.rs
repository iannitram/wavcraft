use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use wavcraft_core::DocState;
use wavcraft_core::loudness::Loudness;
use wavcraft_core::match_loudness::{MATCH_TO, MatchResult, MatchTo, Target};

use super::worker::{Job, Work};

/// A finished Run, for the app to push on the history if the document is still the one it ran on.
pub struct Finished {
    pub base: Arc<DocState>,
    pub result: MatchResult,
    /// The Run's stop flag.
    pub(super) cancel: Arc<AtomicBool>,
}

pub struct MatchUi {
    pub target: Target,
    pub(super) preset: Option<usize>,
    /// The last scan, and the name of the file it measured.
    pub(super) scan: Option<(String, Loudness)>,
    pub(super) job: Option<Job>,
    pub(super) status: Option<(bool, String)>,
    /// The Before and After measures of the last Run, drawn as a table after Run.
    pub(super) result: Option<(Loudness, Loudness)>,
    pub(super) finished: Option<Finished>,
}

/// One row of the Before and After table: a measure and its two values, as drawn.
#[derive(Debug, PartialEq)]
pub struct ResultRow {
    pub label: &'static str,
    pub before: String,
    pub after: String,
}

/// The three rows of the result table, in order: integrated loudness, loudness range, true peak.
/// A value that is not finite (silence) reads "n/a".
pub fn result_rows(before: &Loudness, after: &Loudness) -> Vec<ResultRow> {
    /// Formats a finite loudness metric to one decimal place with `unit`, or `"n/a"` for non-finite values (silence).
    fn shown(x: f64, unit: &str) -> String {
        if x.is_finite() { format!("{x:.1}{unit}") } else { "n/a".to_string() }
    }
    vec![
        ResultRow { label: "Integrated loudness", before: shown(before.integrated_lufs, " LUFS"), after: shown(after.integrated_lufs, " LUFS") },
        ResultRow { label: "Loudness range", before: shown(before.range_lu, " LU"), after: shown(after.range_lu, " LU") },
        ResultRow { label: "True peak", before: shown(before.true_peak_dbtp, " dBTP"), after: shown(after.true_peak_dbtp, " dBTP") },
    ]
}

impl MatchUi {
    /// Creates a `MatchUi` initialized to the default loudness target and first preset with no active scan or run.
    pub fn new() -> MatchUi {
        MatchUi { target: Target::default(), preset: Some(0), scan: None, job: None, status: None, result: None, finished: None }
    }

    /// The stop flag of a Run under way or not yet applied, which also tells one from another.
    pub fn run_flag(&self) -> Option<Arc<AtomicBool>> {
        let job = self.job.as_ref().filter(|j| matches!(j.work, Work::Run(..)));
        self.finished.as_ref().map(|f| f.cancel.clone()).or_else(|| job.map(|j| j.cancel.clone()))
    }

    /// The stop flag of a Scan under way.
    pub fn scan_flag(&self) -> Option<Arc<AtomicBool>> {
        self.job.as_ref().filter(|j| matches!(j.work, Work::Scan(..))).map(|j| j.cancel.clone())
    }

    /// A new file, or the audio changed: the old scan means nothing now.
    pub fn new_file(&mut self) {
        self.scan = None;
        self.status = None;
        self.result = None;
        self.finished = None;
        if let Some(j) = self.job.take() {
            j.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// The audio changed under the scan (an edit, undo or redo).
    pub fn audio_changed(&mut self) {
        self.scan = None;
        self.result = None;
    }

    /// Polls the background worker and takes a completed `Finished` match result for the app to commit to undo history.
    pub fn take_finished(&mut self) -> Option<Finished> {
        self.poll();
        self.finished.take()
    }

    /// Sets a one-line status message (`ok = false` renders in the alert color).
    pub fn say(&mut self, ok: bool, text: String) {
        self.status = Some((ok, text));
    }

    /// After a Run: show its Before and After measures as the table, in place of the status line.
    pub fn show_result(&mut self, before: Loudness, after: Loudness) {
        self.status = None;
        self.result = Some((before, after));
    }

    /// Returns `true` while a background scan or loudness-match job is running, or its result is not yet
    /// taken, so the host keeps repainting and the document is kept in the window.
    pub fn animating(&self) -> bool {
        self.job.is_some() || self.finished.is_some()
    }

    /// Whether switching documents now would lose work: a run, or its result not yet applied.
    /// A scan changes nothing, so it may simply be cancelled.
    pub fn holds_work(&self) -> bool {
        self.finished.is_some() || self.job.as_ref().is_some_and(|j| matches!(j.work, Work::Run(..)))
    }

    /// Check a running scan or run without drawing (the panel may be hidden).
    pub fn tick(&mut self) {
        self.poll();
    }
}

/// The Match To choices' names in panel order (the first is the default). The Match To combo lists these.
pub(super) fn match_to_choices() -> Vec<&'static str> {
    MATCH_TO.iter().map(|(n, _)| *n).collect()
}

/// The text the Match To combo shows for `t`: that choice's name from `MATCH_TO`.
pub(super) fn match_to_name(t: MatchTo) -> &'static str {
    MATCH_TO.iter().find(|(_, m)| *m == t).map_or("", |(n, _)| *n)
}

pub(super) const EMPTY: Loudness = Loudness {
    frames: 0,
    integrated_lufs: f64::NEG_INFINITY,
    range_lu: 0.0,
    true_peak_dbtp: f64::NEG_INFINITY,
    sample_peak_dbfs: f64::NEG_INFINITY,
    max_momentary_lufs: f64::NEG_INFINITY,
};
