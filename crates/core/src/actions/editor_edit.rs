use std::io;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::diagnostics::silence::{self, SilenceError, SilenceParams};
use crate::doc::edit::{self, Clip, EditError, MixOptions, PasteAt};
use crate::generate;

use super::editor::{Editor, Outcome, Repeat, SilenceDone};

impl Editor {
    /// The current clipboard's clip, if it holds one.
    pub fn clipboard(&self) -> Option<&Clip> {
        self.clipboards.get(self.current_clipboard).and_then(Option::as_ref)
    }

    /// Put `clip` in the current clipboard.
    pub fn set_clipboard(&mut self, clip: Clip) {
        if let Some(slot) = self.clipboards.get_mut(self.current_clipboard) {
            *slot = Some(clip);
        }
    }

    /// Insert › Silence: `frames` of silence at `at` on every channel (Audition inserts across
    /// all channels); the inserted range ends up selected.
    pub fn insert_silence(&mut self, at: u64, frames: u64) -> Result<Outcome, EditError> {
        let doc = self.history.current().clone();
        let at = at.min(doc.len_frames());
        let edit = edit::insert_silence(&doc, at, frames, self.crossfades)?;
        self.last = Some(Repeat::InsertSilence(frames));
        let changed = !edit.is_noop();
        let label = edit.label.clone();
        self.history.push_edit(edit);
        Ok(Outcome { doc_changed: changed, selection: at..at + frames, message: changed.then_some(label) })
    }

    /// Generate › Tones / Noise (f21): the generator at index `i` of [`generate::all`] with these
    /// settings, inserted at the cursor (`selection.start`) or replacing the selection, on every
    /// channel, as one undoable step. The new audio ends up selected. `seed` makes noise
    /// repeatable. Not remembered for Repeat Last Command.
    pub fn generate(&mut self, i: u16, params: &[f64], selection: Range<u64>, seed: u64) -> Result<Outcome, EditError> {
        let Some(generator) = generate::all().get(usize::from(i)) else {
            return Err(EditError::Io(io::Error::new(io::ErrorKind::InvalidInput, "no such generator")));
        };
        generate::validate(*generator, params).map_err(|why| EditError::Io(io::Error::new(io::ErrorKind::InvalidInput, why)))?;
        let doc = self.history.current().clone();
        let len = doc.len_frames();
        let range = selection.start.min(len)..selection.end.min(len);
        let rate = doc.sample_rate();
        let frames = (generator.duration(params) * f64::from(rate)).round() as u64;
        let mut sources: Vec<_> = (0..doc.channel_count()).map(|c| generator.source(params, rate, c, seed)).collect();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let edit = edit::generate(&doc, range.clone(), frames, generator.name(), &cancel, |c, out| {
            sources[c].fill(out);
            Ok(())
        })?;
        let changed = !edit.is_noop();
        let label = edit.label.clone();
        self.history.push_edit(edit);
        Ok(Outcome { doc_changed: changed, selection: range.start..range.start + frames, message: changed.then_some(label) })
    }

    /// Edit > Delete Silence with these settings, on `selection` (the whole file when empty),
    /// scanning the active channels and cutting all of them: one undo step "Delete Silence".
    /// Nothing is changed when it is refused.
    pub fn delete_silence(&mut self, selection: Range<u64>, params: &SilenceParams) -> Result<SilenceDone, SilenceError> {
        let doc = self.history.current().clone();
        let len = doc.len_frames();
        let sel = selection.start.min(len)..selection.end.min(len);
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let channels = self.channels.within(doc.channel_count());
        let done = silence::delete_silence(&doc, sel.clone(), channels, params, self.crossfades, &cancel)?;
        let changed = !done.edit.is_noop();
        let message = if changed {
            let secs = done.removed_frames as f64 / f64::from(doc.sample_rate().max(1));
            format!("Delete Silence: {} stretches shortened, {secs:.3} s removed", done.stretches)
        } else {
            "Delete Silence: no silent stretch is long enough".to_string()
        };
        self.history.push_edit(done.edit);
        let new_len = self.len();
        let end = if sel.start < sel.end { sel.end.saturating_sub(done.removed_frames) } else { sel.end };
        let selection = sel.start.min(new_len)..end.max(sel.start).min(new_len);
        Ok(SilenceDone {
            outcome: Outcome { doc_changed: changed, selection, message: Some(message) },
            stretches: done.stretches,
            removed_frames: done.removed_frames,
        })
    }

    /// Insert > Audio from File: `file` (opened into this document's store with
    /// `OpenOptions::into_store`) goes in at the cursor, or in place of the selection, as one
    /// step. The inserted audio ends up selected. The errors are messages for the status bar.
    pub fn insert_file(&mut self, file: &crate::doc::DocState, selection: Range<u64>) -> Result<Outcome, String> {
        let doc = self.history.current().clone();
        let len = doc.len_frames();
        let sel = selection.start.min(len)..selection.end.min(len);
        if !doc.store().same_store(file.store()) {
            return Err("the file was not opened into this document's session store".to_string());
        }
        let at = if sel.start < sel.end { PasteAt::Replace(sel.clone()) } else { PasteAt::Insert(sel.start) };
        let edit = edit::insert_file(&doc, at, file, self.crossfades).map_err(|e| match e {
            EditError::SampleRate { clip, doc } => format!(
                "the file is at {clip} Hz and this document at {doc} Hz; converting sample rates is not supported yet, so nothing was inserted"
            ),
            EditError::Channels { clip, doc } => format!("a {clip}-channel file can't be inserted into a {doc}-channel document"),
            e => e.to_string(),
        })?;
        let changed = !edit.is_noop();
        let label = edit.label.clone();
        self.history.push_edit(edit);
        let end = (sel.start + file.len_frames()).min(self.len());
        Ok(Outcome { doc_changed: changed, selection: sel.start..end, message: changed.then_some(label) })
    }

    /// Edit › Mix Paste at `at`: `source` is the audio to mix in (a file opened as a clip), or
    /// the clipboard when `None`. The pasted stretch ends up selected. This and
    /// [`Editor::clipboard_clip`] are the only places Mix Paste touches the clipboard.
    pub fn mix_paste(&mut self, at: u64, source: Option<Clip>, opts: &MixOptions, cancel: &AtomicBool) -> Result<Outcome, EditError> {
        let doc = self.history.current().clone();
        let at = at.min(doc.len_frames());
        let Some(clip) = source.or_else(|| self.clipboard_clip()) else {
            return Ok(Outcome { doc_changed: false, selection: at..at, message: Some("Mix Paste: the clipboard is empty".to_string()) });
        };
        let channels = self.channels.within(doc.channel_count());
        let pasted = edit::mix_paste_frames(&doc, at, &clip, channels, opts);
        let e = edit::mix_paste(&doc, at, &clip, channels, opts, cancel)?;
        let changed = !e.is_noop();
        let label = e.label.clone();
        self.history.push_edit(e);
        let new_len = self.len();
        Ok(Outcome { doc_changed: changed, selection: at.min(new_len)..(at + pasted).min(new_len), message: changed.then_some(label) })
    }

    /// The clipboard's audio (the one place its content is read).
    fn clipboard_clip(&self) -> Option<Clip> {
        self.clipboard().cloned()
    }

    /// Rename marker `id` (one history step, "Rename Marker"). Returns whether anything changed.
    pub fn rename_marker(&mut self, id: u64, name: &str) -> bool {
        let Some(markers) = self.history.current().markers().with_renamed(id, name) else { return false };
        self.history.push_markers("Rename Marker", Arc::new(markers));
        true
    }

    /// Merge markers `ids` into one range (one history step, "Merge Markers", f58). Returns
    /// whether anything changed.
    pub fn merge_markers(&mut self, ids: &[u64]) -> bool {
        let Some(markers) = self.history.current().markers().merged(ids) else { return false };
        self.history.push_markers("Merge Markers", Arc::new(markers));
        true
    }

    /// Delete markers `ids` (one history step, "Delete Marker"). Returns whether anything changed.
    pub fn delete_markers(&mut self, ids: &[u64]) -> bool {
        let Some(markers) = self.history.current().markers().without(ids) else { return false };
        self.history.push_markers("Delete Marker", Arc::new(markers));
        true
    }

    /// Give marker `id` colour `color` (0 clears; one history step, "Marker Colour", f58).
    pub fn set_marker_color(&mut self, id: u64, color: u8) -> bool {
        let Some(markers) = self.history.current().markers().with_color(id, color) else { return false };
        self.history.push_markers("Marker Colour", Arc::new(markers));
        true
    }

    /// Set marker `id`'s description (one history step, "Marker Description", f58).
    pub fn set_marker_description(&mut self, id: u64, text: &str) -> bool {
        let Some(markers) = self.history.current().markers().with_description(id, text) else { return false };
        self.history.push_markers("Marker Description", Arc::new(markers));
        true
    }

    /// Move marker `id` so it starts at `start`, keeping its length (one history step,
    /// "Move Marker"). Returns whether anything changed.
    pub fn move_marker(&mut self, id: u64, start: u64) -> bool {
        let Some(markers) = self.history.current().markers().with_moved(id, start, self.len()) else { return false };
        self.history.push_markers("Move Marker", Arc::new(markers));
        true
    }

    /// Give marker `id` the extent `range` (an empty range is a point; one history step, "Move
    /// Marker"). A range past the end of the file is refused. Returns whether anything changed.
    pub fn set_marker_extent(&mut self, id: u64, range: Range<u64>) -> bool {
        if range.end.max(range.start) > self.len() {
            return false;
        }
        let Some(markers) = self.history.current().markers().with_extent(id, range) else { return false };
        self.history.push_markers("Move Marker", Arc::new(markers));
        true
    }
}
