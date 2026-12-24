//! Saving or closing a parked document where it is, for the close's prompt: nothing else of the
//! window changes, so work on the current document goes on.

use super::super::WaveApp;

impl WaveApp {
    /// Where the document `doc` is among the parked ones.
    pub(super) fn parked_index(&self, doc: u64) -> Option<usize> {
        self.docs.parked().iter().position(|s| s.doc_id == doc)
    }

    /// Run `f` with the parked document `doc` in the current one's fields, then put both back.
    /// Nothing else of the window changes, so work on the current document goes on.
    pub(super) fn on_parked(&mut self, doc: u64, f: impl FnOnce(&mut Self) -> Result<(), String>) -> Result<(), String> {
        let Some(p) = self.parked_index(doc) else { return Ok(()) };
        self.swap_parked(p);
        let out = f(self);
        self.swap_parked(p);
        out
    }

    /// Exchange the current document's fields with those of the parked document at `p`.
    fn swap_parked(&mut self, p: usize) {
        use std::mem::swap;
        let Some(s) = self.docs.parked_mut().get_mut(p) else { return };
        swap(&mut self.doc, &mut s.doc);
        swap(&mut self.editor, &mut s.editor);
        swap(&mut self.doc_path, &mut s.doc_path);
        swap(&mut self.kept_type, &mut s.kept_type);
        swap(&mut self.doc_id, &mut s.doc_id);
        swap(&mut self.saved, &mut s.saved);
        swap(&mut self.view, &mut s.view);
        swap(&mut self.selection, &mut s.selection);
        swap(&mut self.rebuilding, &mut s.rebuilding);
        swap(&mut self.tempo, &mut s.tempo);
        swap(&mut self.include_meta, &mut s.include_meta);
    }

    /// Close a parked document without asking, stopping the work on it.
    pub(super) fn remove_parked(&mut self, doc: u64) {
        let Some(p) = self.parked_index(doc) else { return };
        if self.transcript_run.running_on() == Some(doc) {
            self.transcript_run.cancel();
            self.drop_transcript("transcript.dropped_closed");
        }
        if self.check_run.doc == doc {
            self.check_run.forget();
        }
        if let Some(a) = self.appending.take_if(|a| matches!(a.to, super::super::AppendTo::Current { doc_id, .. } if doc_id == doc)) {
            a.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.integrating.take_if(|i| i.doc_id == doc);
        if let Some(e) = self.docs.remove_parked(p).and_then(|s| s.editor) {
            let dir = e.history.current().store().dir().to_path_buf();
            drop(e);
            self.recovery.close(&dir);
        }
    }
}
