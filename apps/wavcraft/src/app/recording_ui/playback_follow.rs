//! Play/pause toggle, audio hand-off, marker jump carry, halt, and auto-scroll follow mode.

use crate::app::*;

impl WaveApp {
    /// Toggle playback (or pause/resume an active recording take).
    pub(in crate::app) fn toggle_play(&mut self) {
        if self.rec.is_active() {
            // Space while recording pauses and resumes the take (C029).
            self.rec.set_paused(!self.rec.is_paused());
            return;
        }
        match self.transport.mode {
            Mode::Playing => self.stop_play(),
            Mode::Paused => self.resume_play(),
            Mode::Stopped => {
                if self.play_after_edit {
                    // Play is waiting for an edit (#377): Space cancels that play.
                    self.play_after_edit = false;
                } else if self.player.is_playing() {
                    // Something else is playing (the Playlist): Space stops it.
                    self.halt_play();
                } else {
                    self.start_play();
                }
            }
        }
    }

    /// Hand the player the document to play (or none); playback ends.
    pub(in crate::app) fn set_audio(&mut self, state: Option<DocState>) {
        self.ab = None;
        self.transport.mode = Mode::Stopped;
        self.head_scrub = ScrubState::default();
        // A file's speaker mask and channel count say how it folds down to the device (A134).
        if let Some(st) = &state {
            self.player.set_layout(st.source().channel_mask, st.channel_count());
        }
        self.player.set_audio(state);
    }

    /// Keep the play going from `frame` after a marker jump (#1186): the player seeks to where the
    /// play would be at `frame` (`transport::seek_target`). False, with the play left as it is, when
    /// nothing is playing or `frame` is outside what is played (before its start, or past its end),
    /// so the caller stops the play as before.
    pub(in crate::app) fn carry_play_to(&mut self, frame: f64) -> bool {
        self.ab_leave_before_for_new_play();
        let Some(plan) = self.player.playing_plan() else { return false };
        if frame < plan.start {
            return false;
        }
        let Some(at) = transport::seek_target(&plan, frame) else { return false };
        self.player.seek(at);
        true
    }

    /// Go to a marker's span (a double-click in the Markers panel, or `MARKER select`): the span is
    /// the selection (a point is the cursor, so the playhead sits at the marker), play stops and
    /// the view shows the start.
    pub(in crate::app) fn go_to_marker_span(&mut self, span: Range<u64>) {
        self.selection = Selection { anchor: span.start as usize, head: span.end as usize };
        self.halt_play();
        let frames = self.doc.as_ref().map_or(0, Document::frames);
        self.view.reveal(span.start as f64, self.editor_width, frames);
    }

    /// Stop at once with the cursor left where it is (the file or the cursor changed under it).
    pub(in crate::app) fn halt_play(&mut self) {
        self.play_after_edit = false;
        self.player.stop();
        self.transport.shuttle.stop();
        self.transport.mode = Mode::Stopped;
    }

    /// How the view follows the playhead: the Playback preference (`autoscroll`), unless a manual
    /// scroll turned it off for this play.
    pub(in crate::app) fn follow_mode(&self) -> Option<Follow> {
        if !self.transport.auto_scroll {
            return None;
        }
        match self.settings.autoscroll {
            settings::AutoScroll::Pagewise => Some(Follow::Page),
            settings::AutoScroll::Centred => Some(Follow::Center),
            settings::AutoScroll::Off => None,
        }
    }
}
