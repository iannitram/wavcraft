//! Audio handoff and edit-aware playback replacement across document edits.

use wavcraft_core::DocState;
use wavcraft_core::doc::span::EditSpan;
use wavcraft_core::transport::Plan;

use super::super::Player;
use super::super::state::Command;

impl Player {
    /// Hand over the document to play (stops playback). Nothing is copied: the read-ahead thread
    /// reads it from the store as it plays.
    pub fn set_audio(&self, doc: Option<DocState>) {
        self.stop();
        let _ = self.commands.send(Command::Document(doc));
    }

    /// Hand over an edited document while it plays (f48). `span` says what the edit replaced (see
    /// [`EditSpan::between`]): the play's position, its end and its skipped part move across it,
    /// and a play that is running goes on from the same place in the music. A paused play keeps
    /// its place the same way. The restart takes a new generation, so a callback that began before
    /// the edit cannot write the old position back (#376).
    pub fn replace_audio(&mut self, doc: Option<DocState>, span: &EditSpan) {
        let Some(doc) = doc else {
            self.set_audio(None);
            return;
        };
        self.hand_over(doc, span, None);
    }

    /// [`replace_audio`](Self::replace_audio), but a running or paused play goes on from frame `at`
    /// of `doc` instead of the mapped place (K4.9: a Delete fix restarts at the range start).
    pub fn replace_audio_at(&mut self, doc: DocState, span: &EditSpan, at: u64) {
        self.hand_over(doc, span, Some(at as f64));
    }

    /// The hand-over behind both: map the play across `span`, or restart it at `at`.
    fn hand_over(&mut self, doc: DocState, span: &EditSpan, at: Option<f64>) {
        let len = doc.len_frames() as f64;
        let paused = {
            let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
            match held.as_mut() {
                Some(h) => {
                    h.plan = map_plan(h.plan, span);
                    h.pos = map_frame(h.pos, span);
                    if let Some(at) = at {
                        h.plan = reaching(h.plan, at, len);
                        h.pos = at;
                    }
                    true
                }
                None => false,
            }
        };
        if paused {
            let _ = self.commands.send(Command::Document(Some(doc)));
            return;
        }
        let now = self.shared.snapshot();
        if !now.playing {
            self.stop();
            let _ = self.commands.send(Command::Document(Some(doc)));
            return;
        }
        // The new audio goes to the read-ahead thread before the restart's `Play`, so the ring is
        // primed from it.
        let _ = self.commands.send(Command::Document(Some(doc)));
        let mut from = map_frame(now.file_position(), span);
        let mut plan = map_plan(now.plan, span);
        if let Some(at) = at {
            (plan, from) = (reaching(plan, at, len), at);
        }
        if !self.restart(plan, from, now.rev, now.speed, now.grain) {
            self.shared.halt();
        }
    }
}

/// A file frame moved across an edit (non-finite values stay as they are).
fn map_frame(frame: f64, span: &EditSpan) -> f64 {
    if frame.is_finite() { span.map_position(frame) } else { frame }
}

/// `plan` widened so a play can start at frame `at` of a `len` frame file: nothing before `at`
/// bounds or skips it, and a plan that ended at or before `at` runs to the end of the file.
fn reaching(mut plan: Plan, at: f64, len: f64) -> Plan {
    plan.start = plan.start.min(at);
    if plan.end <= at {
        plan.end = len;
    }
    if plan.skip_start <= at && at < plan.skip_end {
        (plan.skip_start, plan.skip_end) = (0.0, 0.0);
    }
    plan
}

/// The plan with its end, skipped part and start moved across an edit.
fn map_plan(plan: Plan, span: &EditSpan) -> Plan {
    Plan {
        start: map_frame(plan.start, span),
        end: map_frame(plan.end, span),
        skip_start: map_frame(plan.skip_start, span),
        skip_end: map_frame(plan.skip_end, span),
        ..plan
    }
}
