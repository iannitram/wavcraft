//! Transcript finder action execution.

use crate::app::*;

impl WaveApp {
    /// The Transcript panel's finder action (L4.5): `Remove` deletes the chosen rows as one
    /// History step — a filler row is a word of `filler::fillers` (the rows below the filler
    /// count, mapped to word indices as `FILLERS remove <i,j>` maps its indices), a pause row a
    /// range of `filler::pauses`, all cut through `transcript::delete_ranges`; `Shorten` runs the
    /// `FILLERS shorten <ms>` logic on the field's milliseconds.
    pub(in crate::app) fn finder_action(&mut self, action: FinderAction, transcript: &wavcraft_core::transcript::Transcript, ctx: &egui::Context) {
        use wavcraft_core::transcript::{self, filler};
        let rate = transcript.sample_rate;
        match action {
            FinderAction::Remove(rows) => {
                let words = filler::fillers(transcript, &filler::DEFAULT_FILLERS);
                let pauses = filler::pauses(transcript, filler::default_pause_frames(rate));
                // Filler rows as `FILLERS remove` cuts them (merged, quiet-edge snapped), pauses with them: one step.
                let (mut chosen, mut ranges): (Vec<usize>, Vec<Range<u64>>) = (Vec::new(), Vec::new());
                for &row in &rows {
                    if let Some(&word) = words.get(row) {
                        chosen.push(word);
                    } else if let Some(range) = pauses.get(row - words.len()) {
                        ranges.push(range.clone());
                    }
                }
                let Some(editor) = self.editor.as_ref() else { return };
                let doc = editor.history.current();
                let edit = transcript::delete_fillers_and_ranges(doc, &chosen, &ranges, editor.crossfades, "Remove Fillers");
                match edit {
                    Ok(edit) => {
                        if !edit.is_noop() {
                            if let Some(editor) = self.editor.as_mut() {
                                editor.history.push_edit(edit);
                            }
                            self.rebuild(ctx);
                        }
                    }
                    Err(e) => self.error = Some(format!("Remove Fillers: {e}")),
                }
            }
            FinderAction::Shorten(ms) => {
                let keep_frames = ms.saturating_mul(u64::from(rate)) / 1000;
                let pauses = filler::pauses(transcript, filler::default_pause_frames(rate));
                let cuts = filler::plan_shortens(&pauses, keep_frames);
                if cuts.is_empty() {
                    return;
                }
                let Some(editor) = self.editor.as_ref() else { return };
                let doc = editor.history.current();
                let edit = transcript::delete_ranges(doc, &cuts, editor.crossfades, "Shorten Pauses");
                match edit {
                    Ok(edit) => {
                        if !edit.is_noop() {
                            if let Some(editor) = self.editor.as_mut() {
                                editor.history.push_edit(edit);
                            }
                            self.rebuild(ctx);
                        }
                    }
                    Err(e) => self.error = Some(format!("Shorten Pauses: {e}")),
                }
            }
        }
    }
}
