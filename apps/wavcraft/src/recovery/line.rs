//! Auto Save in the status line: one place for every journal's failure, so that one journal
//! being written again does not hide that another still fails.

use super::{Recovery, Report};

impl Recovery {
    /// Put what Auto Save has to say into the status line `line`. A failure replaces what is
    /// there. A journal written again takes down its own message only, and the message of a
    /// journal that still fails takes its place.
    pub fn tell(&mut self, line: &mut Option<String>) {
        while let Some(report) = self.take_report() {
            match report {
                Report::Failed(message) => *line = Some(message),
                Report::Cleared(message) if line.as_ref() == Some(&message) => *line = self.still_failing(),
                Report::Cleared(_) => {}
            }
        }
    }

    /// The message of a journal that is still failing: the current document's first.
    fn still_failing(&self) -> Option<String> {
        std::iter::once(&self.retry).chain(self.refiles.iter().map(|r| &r.retry)).find_map(|r| r.message()).map(str::to_owned)
    }
}
