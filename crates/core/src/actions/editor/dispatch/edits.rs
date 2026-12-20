//! Document-modifying, clipboard, and effect dispatch handlers for [`Editor`].

use std::ops::Range;

use crate::diagnostics::{declick, declip};
use crate::doc::DocState;
use crate::doc::edit::{self, ChannelMask, Crossfades, EditError, PasteAt};
use crate::effects::{self, FadeCurve, FadeDir};

use super::super::{Editor, Outcome, Repeat};
use crate::actions::catalog::{ActionId, clipboard_index};

impl Editor {
    /// Execute an edit, clipboard, or effect action and commit any resulting history entry.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_edit_action(
        &mut self,
        id: ActionId,
        doc: &DocState,
        sel: &Range<u64>,
        len: u64,
        channels: ChannelMask,
        xf: Crossfades,
        params: Option<Vec<f64>>,
    ) -> Result<Option<Outcome>, EditError> {
        let unchanged = |selection: Range<u64>| Ok(Some(Outcome { doc_changed: false, selection, message: None }));
        let whole_if_empty = |r: &Range<u64>| if r.start < r.end { r.clone() } else { 0..len };
        let edit = match id {
            ActionId::Undo | ActionId::Redo => {
                let moved = if id == ActionId::Undo { self.history.undo() } else { self.history.redo() };
                let new_len = self.len();
                let selection = sel.start.min(new_len)..sel.end.min(new_len);
                return Ok(Some(Outcome { doc_changed: moved.is_some(), selection, message: None }));
            }
            ActionId::Copy => {
                let clip = edit::copy(doc, whole_if_empty(sel), channels)?;
                self.set_clipboard(clip);
                return unchanged(sel.clone());
            }
            ActionId::Cut => {
                let range = whole_if_empty(sel);
                let (e, clip) = edit::cut(doc, range.clone(), channels, xf)?;
                self.set_clipboard(clip);
                let at = if e.state.len_frames() < len { range.start..range.start } else { range };
                (e, at)
            }
            ActionId::Paste => {
                let Some(clip) = self.clipboard().cloned() else { return unchanged(sel.clone()) };
                let at = if sel.start < sel.end { PasteAt::Replace(sel.clone()) } else { PasteAt::Insert(sel.start) };
                let e = edit::paste(doc, at, &clip, channels, xf)?;
                (e, sel.start..sel.start + clip.len_frames())
            }
            ActionId::Clipboard1 | ActionId::Clipboard2 | ActionId::Clipboard3 | ActionId::Clipboard4 | ActionId::Clipboard5 => {
                self.current_clipboard = clipboard_index(id).unwrap_or(0);
                let msg = format!("Clipboard {} is current", self.current_clipboard + 1);
                return Ok(Some(Outcome { doc_changed: false, selection: sel.clone(), message: Some(msg) }));
            }
            ActionId::Delete => {
                let e = edit::delete(doc, sel.clone(), channels, xf)?;
                let at = if e.state.len_frames() < len { sel.start..sel.start } else { sel.clone() };
                (e, at)
            }
            ActionId::Silence => (edit::silence(doc, sel.clone(), channels, xf)?, sel.clone()),
            ActionId::Crop => {
                let e = edit::crop(doc, sel.clone(), channels, xf)?;
                let new_len = e.state.len_frames();
                let at = if new_len < len { 0..new_len } else { sel.clone() };
                (e, at)
            }
            ActionId::Effect(i) => {
                let Some(effect) = effects::all().get(usize::from(i)) else { return unchanged(sel.clone()) };
                let cancel = std::sync::atomic::AtomicBool::new(false);
                let params = params.unwrap_or_else(|| effects::Params::defaults(*effect));
                let e = effects::apply(*effect, &params, doc, sel.clone(), channels, xf, &cancel)?;
                self.last = Some(Repeat::Effect(i, params));
                (e, sel.clone())
            }
            ActionId::DeClip => {
                let defaults = declip::Params::default();
                let v = params.unwrap_or_else(|| vec![defaults.threshold_db, f64::from(defaults.min_run)]);
                let min_run = match v.get(1) {
                    Some(m) if m.fract() == 0.0 && *m >= 0.0 && *m <= f64::from(u32::MAX) => *m as u32,
                    _ => return Err(EditError::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, "min_run must be a whole number"))),
                };
                let p = declip::Params { threshold_db: v.first().copied().unwrap_or(f64::NAN), min_run };
                let cancel = std::sync::atomic::AtomicBool::new(false);
                let r = declip::declip(doc, sel.clone(), channels, &p, xf, &cancel)?;
                self.last = Some(Repeat::DeClip(v));
                (r.edit, sel.clone())
            }
            ActionId::DeClick => {
                let d = declick::Params::default();
                let v = params.unwrap_or_else(|| vec![d.sensitivity, d.max_width_ms]);
                let p = declick::Params::from_list(&v);
                let cancel = std::sync::atomic::AtomicBool::new(false);
                let r = declick::declick(doc, sel.clone(), channels, &p, xf, &cancel)?;
                self.last = Some(Repeat::DeClick(v));
                (r.edit, sel.clone())
            }
            ActionId::AutoClick => {
                let d = declick::AutoParams::default();
                let v = params.unwrap_or_else(|| vec![d.threshold, d.complexity]);
                let p = declick::AutoParams::from_list(&v);
                let cancel = std::sync::atomic::AtomicBool::new(false);
                let r = declick::auto_click_remove(doc, sel.clone(), channels, &p, xf, &cancel)?;
                self.last = Some(Repeat::AutoClick(v));
                (r.edit, sel.clone())
            }
            ActionId::Reverse
            | ActionId::Amplify
            | ActionId::Normalize
            | ActionId::FadeInLinear
            | ActionId::FadeInCosine
            | ActionId::FadeOutLinear
            | ActionId::FadeOutCosine => {
                let range = whole_if_empty(sel);
                let e = match id {
                    ActionId::Reverse => effects::reverse(doc, range, channels, xf)?,
                    ActionId::Amplify => effects::amplify(doc, range, channels, self.params.amplify_db, xf)?,
                    ActionId::Normalize => effects::normalize(doc, range, channels, self.params.normalize_db, xf)?,
                    ActionId::FadeInLinear => effects::fade(doc, range, channels, FadeDir::In, FadeCurve::Linear, xf)?,
                    ActionId::FadeInCosine => effects::fade(doc, range, channels, FadeDir::In, FadeCurve::RaisedCosine, xf)?,
                    ActionId::FadeOutLinear => effects::fade(doc, range, channels, FadeDir::Out, FadeCurve::Linear, xf)?,
                    _ => effects::fade(doc, range, channels, FadeDir::Out, FadeCurve::RaisedCosine, xf)?,
                };
                (e, sel.clone())
            }
            _ => return Ok(None),
        };
        let (edit, selection) = edit;
        let changed = !edit.is_noop();
        let label = edit.label.clone();
        self.history.push_edit(edit);
        let new_len = self.len();
        Ok(Some(Outcome {
            doc_changed: changed,
            selection: selection.start.min(new_len)..selection.end.min(new_len),
            message: changed.then_some(label),
        }))
    }
}
