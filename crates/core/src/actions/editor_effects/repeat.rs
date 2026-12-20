use std::ops::Range;

use super::super::catalog::ActionId;
use super::super::editor::{Editor, Outcome, Repeat, RepeatDialog};
use crate::doc::edit::EditError;
use crate::effects;

impl Editor {
    /// Repeat Last Command: runs the last repeatable command again with the same settings on
    /// `selection` (or inserts the same frame count at `selection.start` for Insert Silence).
    pub fn repeat(&mut self, selection: Range<u64>) -> Result<Outcome, EditError> {
        match self.last.clone() {
            Some(Repeat::Action(id)) => self.run(id, selection),
            Some(Repeat::Effect(i, params)) => self.run_effect(i, params, selection),
            Some(Repeat::DeClip(params)) => self.run_declip(params, selection),
            Some(Repeat::DeClick(params)) => self.run_declick(params, selection),
            Some(Repeat::AutoClick(params)) => self.run_auto_click(params, selection),
            Some(Repeat::InsertSilence(frames)) => self.insert_silence(selection.start, frames),
            None => Ok(Outcome { doc_changed: false, selection, message: Some("There is no command to repeat yet".to_string()) }),
        }
    }

    /// Returns what [`ActionId::RepeatLastDialog`] (`F2` / `Ctrl+R`) opens or runs for `selection`.
    pub fn repeat_dialog(&self, selection: &Range<u64>) -> RepeatDialog {
        if !self.enabled(ActionId::RepeatLast, selection) {
            return RepeatDialog::Unavailable;
        }
        match self.last.clone() {
            Some(Repeat::Effect(i, params)) => {
                let has_dialog = effects::all().get(usize::from(i)).is_some_and(|effect| !effect.parameters().is_empty());
                if has_dialog { RepeatDialog::Effect(i, params) } else { RepeatDialog::RunNow }
            }
            Some(Repeat::InsertSilence(frames)) => RepeatDialog::InsertSilence(frames),
            Some(_) => RepeatDialog::RunNow,
            None => RepeatDialog::Unavailable,
        }
    }

    /// Sets an effect parameter in dB (`amplify.db` or `normalize.db`).
    /// Rejects non-finite values, out-of-range values, and unknown parameter names.
    pub fn set_param(&mut self, name: &str, value: f32) -> Result<(), String> {
        if !value.is_finite() {
            return Err(format!("{name}: {value} is not a number"));
        }
        match name {
            "amplify.db" if value <= effects::MAX_GAIN_DB => self.params.amplify_db = value,
            "normalize.db" if (-144.0..=24.0).contains(&value) => self.params.normalize_db = value,
            "amplify.db" | "normalize.db" => return Err(format!("{name}: {value} is out of range")),
            _ => return Err(format!("no parameter named {name:?} (amplify.db, normalize.db)")),
        }
        Ok(())
    }

    /// Process › Stretch and Pitch (f127) on `selection` (the whole file when empty): scales duration
    /// by `ratio` (clamped to `0.1..=10.0` for selection length) and shifts pitch by `semitones`.
    /// Not remembered by Repeat Last Command.
    pub fn stretch_pitch(&mut self, ratio: f64, semitones: f64, selection: Range<u64>) -> Result<Outcome, EditError> {
        let doc = self.history.current().clone();
        let len = doc.len_frames();
        let sel = selection.start.min(len)..selection.end.min(len);
        let range = if sel.start < sel.end { sel } else { 0..len };
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let edit = crate::timepitch::stretch_pitch(&doc, range.clone(), ratio, semitones, self.crossfades, &cancel)?;
        let changed = !edit.is_noop();
        let label = edit.label.clone();
        let new_len = range.end - range.start;
        let new_len = (new_len as f64 * ratio.clamp(0.1, 10.0)).round() as u64;
        self.history.push_edit(edit);
        let end = (range.start + new_len).min(self.len());
        Ok(Outcome { doc_changed: changed, selection: range.start..end, message: changed.then_some(label) })
    }

    /// Runs the effect at index `i` of [`effects::all`] with `params` on `selection` (the whole file when empty),
    /// remembering both for Repeat Last Command. Out-of-range settings are refused without mutating state.
    pub fn run_effect(&mut self, i: u16, params: Vec<f64>, selection: Range<u64>) -> Result<Outcome, EditError> {
        self.run_with(ActionId::Effect(i), selection, Some(params))
    }

    /// Runs Diagnostics › DeClipper with `[threshold_db, min_run]` on `selection` (whole file when empty)
    /// as one undo step named "DeClipper".
    pub fn run_declip(&mut self, params: Vec<f64>, selection: Range<u64>) -> Result<Outcome, EditError> {
        self.run_with(ActionId::DeClip, selection, Some(params))
    }

    /// Runs Diagnostics › DeClicker with `[sensitivity, max_width_ms]` on `selection` (whole file when empty)
    /// as one undo step named "DeClicker".
    pub fn run_declick(&mut self, params: Vec<f64>, selection: Range<u64>) -> Result<Outcome, EditError> {
        self.run_with(ActionId::DeClick, selection, Some(params))
    }

    /// Runs Diagnostics › Automatic Click Remover with `[threshold, complexity]` on `selection`
    /// (whole file when empty) as one undo step named "Automatic Click Remover".
    pub fn run_auto_click(&mut self, params: Vec<f64>, selection: Range<u64>) -> Result<Outcome, EditError> {
        self.run_with(ActionId::AutoClick, selection, Some(params))
    }
}
