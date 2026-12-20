use std::time::{Duration, Instant};

use wavcraft_core::actions::Editor;
use wavcraft_core::autosave::{Autosaver, Snapshot};

use super::Recovery;

impl Recovery {
    /// Apply the Auto Save preferences (called every frame; cheap). Turning Auto Save off stops
    /// new journals; the one already on disk stays, as it is the newest durable state.
    pub fn configure(&mut self, enabled: bool, interval_secs: u64) {
        self.enabled = enabled;
        self.interval = Duration::from_secs(interval_secs.max(1));
    }

    /// Drop the open document's journal writer (when the document closes or Auto Save is turned off).
    pub fn stop(&mut self) {
        self.saver = None;
        self.last_sig = None;
        self.last_offer = None;
    }

    /// Called every frame: keep the journal of the open document current. `unsaved`: the current
    /// step differs from the file on disk. A document nobody has changed gets no journal (a crash
    /// then loses nothing); once there is one, it follows every change, undo included.
    pub fn track(&mut self, editor: Option<&Editor>, unsaved: bool, ctx: &egui::Context) {
        let Some(editor) = editor else {
            self.stop();
            return;
        };
        if !self.enabled {
            self.stop();
            return;
        }
        let dir = editor.history.current().store().dir().to_path_buf();
        if self.saver.as_ref().is_none_or(|(d, _)| *d != dir) {
            // A new document: the old writer goes first (so its store can close), then the new one.
            self.saver = None;
            let saver = Autosaver::start(editor.history.current().store());
            // A recovered document is unsaved from the start: its journal is written at once, so
            // the blocks it names are held from now on.
            if unsaved {
                saver.offer(Snapshot::of(&editor.history));
                self.last_offer = Some(Instant::now());
            } else {
                self.last_offer = None;
            }
            self.saver = Some((dir, saver));
            self.last_sig = Some(Snapshot::signature(&editor.history));
            return;
        }
        let Some((_, saver)) = &self.saver else { return };
        let sig = Snapshot::signature(&editor.history);
        if Some(sig) == self.last_sig || !(unsaved || saver.stats().written > 0 || saver.stats().offered > 0) {
            return;
        }
        if let Some(wait) = self.last_offer.and_then(|t| self.interval.checked_sub(t.elapsed())) {
            ctx.request_repaint_after(wait);
            return;
        }
        saver.offer(Snapshot::of(&editor.history));
        self.last_sig = Some(sig);
        self.last_offer = Some(Instant::now());
    }

    /// `offered written failed pending` of the open document's writer.
    pub fn stats(&self) -> (u64, u64, u64, bool) {
        self.saver.as_ref().map_or((0, 0, 0, false), |(_, s)| {
            let st = s.stats();
            (st.offered, st.written, st.failed, st.pending())
        })
    }
}
