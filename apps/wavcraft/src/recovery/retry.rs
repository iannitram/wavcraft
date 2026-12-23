//! What to do when a journal write fails: say so once, and try again later, waiting twice as
//! long after each failure in a row.

use std::time::{Duration, Instant};

/// The wait before the first retry.
const FIRST: Duration = Duration::from_secs(5);
/// The longest wait between retries.
const LONGEST: Duration = Duration::from_secs(300);

/// What the window should do to its status line.
#[derive(Debug, PartialEq, Eq)]
pub enum Report {
    /// Show this error.
    Failed(String),
    /// The journal is written again: take this error down, if it is still the one shown.
    Cleared(String),
}

/// The failures of one journal writer.
#[derive(Default)]
pub(super) struct Retry {
    /// The writer's failure and success counts when last looked at.
    failed: u64,
    written: u64,
    /// How long the last wait was.
    wait: Duration,
    /// When to try again.
    pub(super) due: Option<Instant>,
    /// The message of the run of failures going on, already reported.
    shown: Option<String>,
    pub(super) report: Option<Report>,
}

impl Retry {
    /// No more tries for now: take down the message that promised them.
    pub(super) fn give_up(&mut self) -> Option<Report> {
        self.report = None;
        self.shown.take().map(Report::Cleared)
    }

    /// Whether `message` is up for this journal.
    pub(super) fn shows(&self, message: &str) -> bool {
        self.shown.as_deref() == Some(message)
    }

    /// The message of the run of failures going on, if one is.
    pub(super) fn message(&self) -> Option<&str> {
        self.shown.as_deref()
    }

    /// Take in the counts of a writer with nothing pending; `error` is its last attempt's.
    pub(super) fn observe(&mut self, failed: u64, written: u64, error: Option<String>, now: Instant) {
        match error {
            Some(error) if failed > self.failed => {
                self.wait = if self.wait.is_zero() { FIRST } else { (self.wait * 2).min(LONGEST) };
                self.due = Some(now + self.wait);
                if self.shown.is_none() {
                    let message = format!("Auto Save could not write the recovery journal: {error}. It will keep trying.");
                    self.report = Some(Report::Failed(message.clone()));
                    self.shown = Some(message);
                }
            }
            None if written > self.written => {
                self.wait = Duration::ZERO;
                self.due = None;
                if let Some(message) = self.shown.take() {
                    self.report = Some(Report::Cleared(message));
                }
            }
            _ => {}
        }
        (self.failed, self.written) = (failed, written);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_double_up_to_the_limit_and_start_over_after_a_success() {
        let (mut r, t) = (Retry::default(), Instant::now());
        let mut waits = Vec::new();
        for n in 1..=9 {
            r.observe(n, 0, Some("disk full".into()), t);
            waits.push(r.due.map(|d| (d - t).as_secs()).unwrap());
            assert_eq!(r.report.take().is_some(), n == 1, "one report for a run of failures");
            r.observe(n, 0, Some("disk full".into()), t);
            assert!(r.report.is_none());
        }
        assert_eq!(waits, [5, 10, 20, 40, 80, 160, 300, 300, 300]);
        r.observe(9, 1, None, t);
        assert!(matches!(r.report.take(), Some(Report::Cleared(_))) && r.due.is_none());
        r.observe(10, 1, Some("disk full".into()), t);
        assert_eq!(r.due, Some(t + FIRST));
        assert!(matches!(r.report, Some(Report::Failed(_))));
    }
}
