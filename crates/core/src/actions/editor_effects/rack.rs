use std::ops::Range;

use super::super::editor::{Editor, Outcome};
use crate::doc::edit::EditError;

impl Editor {
    /// Processes `selection` (the whole file when empty) through the Effects Rack as one undo step
    /// named "Effects Rack" (f31). An empty document or inactive rack leaves state unchanged.
    pub fn run_rack(&mut self, rack: &crate::rack::RackConfig, selection: Range<u64>) -> Result<Outcome, EditError> {
        let len = self.len();
        let sel = selection.start.min(len)..selection.end.min(len);
        if len == 0 || !rack.is_active() {
            return Ok(Outcome { doc_changed: false, selection: sel, message: Some("The Effects Rack has nothing switched on".to_string()) });
        }
        let doc = self.history.current().clone();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let edit = crate::rack::apply(rack, &doc, sel.clone(), self.channels.within(doc.channel_count()), self.crossfades, &cancel)?;
        let changed = !edit.is_noop();
        let label = edit.label.clone();
        self.history.push_edit(edit);
        Ok(Outcome { doc_changed: changed, selection: sel, message: changed.then_some(label) })
    }

    /// Like [`Editor::run_rack`], but appends `tail_frames` frames of rack ring-out after the processed range
    /// ([`crate::rack::apply_with_tail`]). An empty document or inactive rack changes nothing and adds no tail.
    pub fn run_rack_with_tail(&mut self, rack: &crate::rack::RackConfig, selection: Range<u64>, tail_frames: u64) -> Result<Outcome, EditError> {
        let len = self.len();
        let sel = selection.start.min(len)..selection.end.min(len);
        if len == 0 || !rack.is_active() {
            return Ok(Outcome { doc_changed: false, selection: sel, message: Some("The Effects Rack has nothing switched on".to_string()) });
        }
        let doc = self.history.current().clone();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let edit =
            crate::rack::apply_with_tail(rack, &doc, sel.clone(), self.channels.within(doc.channel_count()), self.crossfades, &cancel, tail_frames)?;
        let changed = !edit.is_noop();
        let label = edit.label.clone();
        self.history.push_edit(edit);
        let (start, end) = if sel.start < sel.end { (sel.start, sel.end) } else { (0, len) };
        Ok(Outcome { doc_changed: changed, selection: start..end + tail_frames, message: changed.then_some(label) })
    }
}
