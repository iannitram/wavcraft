use std::ops::Range;

use crate::doc::edit::{self, EditError};
use crate::effects;
use crate::stft::{Stft, blend_in_band, read_padded};
use crate::view::{LassoSelection, SpectralSelection};

use super::catalog::ActionId;
use super::editor::{Editor, Outcome, Repeat, RepeatDialog};

impl Editor {
    /// Repeat Last Command: the last repeatable command again, with the same settings, on
    /// `selection` (Insert Silence: the same length at the cursor).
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

    /// What [`ActionId::RepeatLastDialog`] (`F2` / `Ctrl+R`) opens or runs for `selection`.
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

    /// Set a number the effects use: `amplify.db` or `normalize.db`.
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

    /// Process › Stretch and Pitch (f127) on `selection` (the whole file when empty): the range
    /// becomes `ratio` times as long (pitch kept) and is then shifted by `semitones`. The
    /// result ends up selected. Not remembered by Repeat Last Command.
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

    /// Run the effect at index `i` of [`effects::all`] with these settings on `selection` (the
    /// whole file when empty), and remember both for Repeat Last Command. Settings outside the
    /// effect's ranges are refused and nothing changes.
    pub fn run_effect(&mut self, i: u16, params: Vec<f64>, selection: Range<u64>) -> Result<Outcome, EditError> {
        self.run_with(ActionId::Effect(i), selection, Some(params))
    }

    /// Run the effect at index `i` of [`effects::all`] with these settings over the spectral
    /// selection's time range (the whole file when empty), widened by the band's time feather,
    /// blended through the selection's mask; one undo step named after the effect.
    pub fn run_effect_in_band(&mut self, i: u16, params: Vec<f64>, spectral: &SpectralSelection) -> Result<Outcome, EditError> {
        let len = self.len();
        let mut range = (spectral.time.start() as u64).min(len)..(spectral.time.end() as u64).min(len);
        if range.start >= range.end {
            range = 0..len;
        }
        self.run_effect_masked(i, params, range, spectral.band.feather_ms, |frame, hz| spectral.mask(frame, hz))
    }

    /// Run the effect at index `i` of [`effects::all`] with these settings over a [`LassoSelection`]
    /// outline's time extent, widened by the outline's time feather and blended through its mask;
    /// one undo step named after the effect (C4.7).
    pub fn run_effect_in_lasso(&mut self, i: u16, params: Vec<f64>, lasso: &LassoSelection) -> Result<Outcome, EditError> {
        let len = self.len();
        let Some(extent) = lasso.time_range() else {
            return Ok(Outcome { doc_changed: false, selection: 0..0, message: None });
        };
        let range = (extent.start() as u64).min(len)..(extent.end() as u64).min(len);
        if range.start >= range.end {
            return Ok(Outcome { doc_changed: false, selection: range, message: None });
        }
        self.run_effect_masked(i, params, range, lasso.feather_ms, |frame, hz| lasso.mask(frame, hz))
    }

    fn run_effect_masked(
        &mut self,
        i: u16,
        params: Vec<f64>,
        range: Range<u64>,
        feather_ms: f32,
        mask: impl Fn(usize, f32) -> f32,
    ) -> Result<Outcome, EditError> {
        let len = self.len();
        let doc = self.history.current().clone();
        let Some(effect) = effects::all().get(usize::from(i)) else {
            return Ok(Outcome { doc_changed: false, selection: range, message: None });
        };
        let pad = (feather_ms.max(0.0) * doc.sample_rate() as f32 / 1000.0).round() as u64;
        let widened = range.start.saturating_sub(pad)..range.end.saturating_add(pad).min(len);
        if widened.start >= widened.end {
            return Ok(Outcome { doc_changed: false, selection: range, message: None });
        }
        let channels = self.channels.within(doc.channel_count());
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let effect_edit = effects::apply(*effect, &params, &doc, widened.clone(), channels, self.crossfades, &cancel)?;
        let stft = Stft::new(8192, 50).map_err(EditError::Unsupported)?;
        let active = channels.active(doc.channel_count());
        let mut blended: Vec<Vec<f32>> = Vec::with_capacity(active.len());
        for &channel in &active {
            let count = (widened.end - widened.start) as usize;
            let untouched = read_padded(&doc, channel, widened.start as i64, count).map_err(EditError::Io)?;
            let processed = read_padded(&effect_edit.state, channel, widened.start as i64, count).map_err(EditError::Io)?;
            let out = blend_in_band(&stft, &untouched, &processed, widened.start as i64, doc.sample_rate(), &mask).map_err(EditError::Unsupported)?;
            blended.push(out);
        }
        let final_edit = edit::replace_range(&doc, widened.clone(), channels, effect.name(), self.crossfades, &cancel, |at, _input, output| {
            let offset = (at - widened.start) as usize;
            for (out, kept) in output.iter_mut().zip(&blended) {
                let take = out.len().min(kept.len().saturating_sub(offset));
                out[..take].copy_from_slice(&kept[offset..offset + take]);
            }
            Ok(())
        })?;
        let changed = !final_edit.is_noop();
        let label = final_edit.label.clone();
        self.history.push_edit(final_edit);
        self.last = Some(Repeat::Effect(i, params));
        Ok(Outcome { doc_changed: changed, selection: range, message: changed.then_some(label) })
    }

    /// Run Diagnostics › DeClipper with `[threshold_db, min_run]` (both inside the ranges of
    /// [`crate::diagnostics::declip::Params`], or the call is refused and nothing changes) on `selection` (the whole
    /// file when empty); one undo step "DeClipper".
    pub fn run_declip(&mut self, params: Vec<f64>, selection: Range<u64>) -> Result<Outcome, EditError> {
        self.run_with(ActionId::DeClip, selection, Some(params))
    }

    /// Run Diagnostics › DeClicker with `[sensitivity, max_width_ms]` (inside the ranges of
    /// [`crate::diagnostics::declick::Params`], or the call is refused and nothing changes) on `selection` (the whole
    /// file when empty); one undo step "DeClicker".
    pub fn run_declick(&mut self, params: Vec<f64>, selection: Range<u64>) -> Result<Outcome, EditError> {
        self.run_with(ActionId::DeClick, selection, Some(params))
    }

    /// Run Diagnostics › Automatic Click Remover with `[threshold, complexity]` on `selection`
    /// (the whole file when empty); one undo step "Automatic Click Remover".
    pub fn run_auto_click(&mut self, params: Vec<f64>, selection: Range<u64>) -> Result<Outcome, EditError> {
        self.run_with(ActionId::AutoClick, selection, Some(params))
    }

    /// Process `selection` (the whole file when empty) through the Effects Rack as one undo step
    /// named "Effects Rack" (f31). An inactive rack changes nothing.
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

    /// Like [`Editor::run_rack`], but the rack rings out: `tail_frames` frames are added after the
    /// selection (the whole file when empty) and filled with what the rack does to silence
    /// ([`crate::rack::apply_with_tail`]). One undo step named "Effects Rack". The returned
    /// selection is the processed range plus the tail. An inactive rack changes nothing and adds
    /// no tail.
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
