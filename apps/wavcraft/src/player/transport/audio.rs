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
    /// of `doc` instead of the mapped place (K4.9: a Delete fix restarts at the range start). The
    /// play keeps its end; one that ended at or before `at` plays as many frames as it asked for
    /// from `at` instead. It never runs past the end of `doc`.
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
                    let asked = h.plan.end - h.plan.start;
                    h.plan = map_plan(h.plan, span);
                    h.pos = map_frame(h.pos, span);
                    if let Some(at) = at {
                        h.plan = reaching(h.plan, asked, at, len, h.rev);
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
            (plan, from) = (reaching(plan, now.plan.end - now.plan.start, at, len, now.rev), at);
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

/// `plan` moved so a play can start at frame `at` of a `len` frame file: nothing before `at`
/// bounds or skips it. A plan that ended at or before `at`, or a reverse one that began at or
/// after it, covers `asked` frames (its length before
/// the edit) from there, forwards or (`rev`) backwards, so that a bounded play, looping or not,
/// stays bounded. It never ends past `len`.
fn reaching(mut plan: Plan, asked: f64, at: f64, len: f64, rev: bool) -> Plan {
    if plan.end <= at || (rev && at > 0.0 && plan.start >= at) {
        // Backwards the play runs from `at` down, and a loop wraps to `at` again; forwards a loop
        // must not wrap back to where the old window was. Nothing lies before frame 0, so a
        // reverse play from there keeps a window that is not empty.
        (plan.start, plan.end) = if rev && at > 0.0 { ((at - asked).max(0.0), at) } else { (at, at + asked) };
    }
    plan.start = plan.start.min(at);
    plan.end = plan.end.min(len);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_play_that_ended_before_the_restart_covers_as_much_as_it_asked_for() {
        let old = Plan::new(100.0, 400.0);
        for (at, rev, start, end) in [(5_000.0, false, 5_000.0, 5_300.0), (5_000.0, true, 4_700.0, 5_000.0), (200.0, true, 100.0, 400.0)] {
            let got = reaching(old, 300.0, at, 10_000.0, rev);
            assert_eq!((got.start, got.end), (start, end), "from {at}, reverse {rev}");
        }
        // A reverse play wholly past the restart point has nothing to run down to in its old range.
        let got = reaching(Plan::new(6_000.0, 6_300.0), 300.0, 5_000.0, 10_000.0, true);
        assert_eq!((got.start, got.end), (4_700.0, 5_000.0));
        // A reverse play near the start of the file stops at the file's first frame.
        for (at, end) in [(200.0, 200.0), (0.0, 300.0)] {
            let got = reaching(Plan::new(0.0, 0.0), 300.0, at, 10_000.0, true);
            assert_eq!((got.start, got.end), (0.0, end), "from {at}");
        }
    }

    #[test]
    fn a_looping_reverse_play_restarted_past_its_range_never_goes_behind_the_restart_point() {
        let old = Plan { looping: true, ..Plan::new(100.0, 400.0) };
        let got = reaching(old, 300.0, 5_000.0, 10_000.0, true);
        // One frame past the low end wraps to just under the restart point.
        let wrapped = got.normalize_rev(got.start - 1.0).expect("a loop goes on");
        assert!((4_998.0..5_000.0).contains(&wrapped), "{wrapped}");
    }
}
