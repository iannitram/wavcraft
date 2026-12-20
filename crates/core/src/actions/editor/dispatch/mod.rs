//! Action dispatch entry points for [`Editor`], delegating edits, markers, and UI passthroughs.

mod edits;
mod markers;
mod passthrough;

use std::ops::Range;

use crate::diagnostics::silence::{SilenceError, SilenceParams};
use crate::doc::edit::EditError;

use super::super::catalog::{ActionId, action, repeatable, toggle_snap};
use super::{Editor, Outcome, Repeat};

impl Editor {
    /// Run `id` on `selection`. A disabled action does nothing and says why.
    pub fn run(&mut self, id: ActionId, selection: Range<u64>) -> Result<Outcome, EditError> {
        self.run_with(id, selection, None)
    }

    /// Run `id` on `selection` with optional parameter overrides for effects and diagnostics.
    pub(in crate::actions) fn run_with(&mut self, id: ActionId, selection: Range<u64>, params: Option<Vec<f64>>) -> Result<Outcome, EditError> {
        let len = self.len();
        let sel = selection.start.min(len)..selection.end.min(len);
        if !self.enabled(id, &sel) {
            return Ok(Outcome { doc_changed: false, selection: sel, message: Some(format!("{} is not available now", action(id).menu)) });
        }
        if repeatable(id) {
            self.last = Some(Repeat::Action(id));
        }
        if let Some(outcome) = self.run_immediate(id, &sel)? {
            return Ok(outcome);
        }
        let doc = self.history.current().clone();
        let (xf, channels) = (self.crossfades, self.channels.within(doc.channel_count()));
        if let Some(outcome) = self.run_marker_action(id, &doc, &sel, len)? {
            return Ok(outcome);
        }
        if passthrough::is_passthrough(id) {
            return Ok(Outcome { doc_changed: false, selection: sel, message: None });
        }
        if let Some(outcome) = self.run_edit_action(id, &doc, &sel, len, channels, xf, params)? {
            return Ok(outcome);
        }
        Ok(Outcome { doc_changed: false, selection: sel, message: None })
    }

    /// Handle actions that bypass history snapshots (repeat, snap toggles, channels, silence, zero crossings).
    fn run_immediate(&mut self, id: ActionId, sel: &Range<u64>) -> Result<Option<Outcome>, EditError> {
        let out = match id {
            ActionId::RepeatLast => self.repeat(sel.clone())?,
            ActionId::SnapToggle
            | ActionId::SnapZeroToggle
            | ActionId::SnapRulerCoarseToggle
            | ActionId::SnapRulerFineToggle
            | ActionId::SnapEdgesToggle
            | ActionId::SnapMarkersToggle => Outcome { doc_changed: false, selection: sel.clone(), message: toggle_snap(&mut self.snap, id) },
            ActionId::ToggleChannel(n) => self.toggle_channel(usize::from(n), sel.clone()),
            ActionId::DeleteSilence => match self.delete_silence(sel.clone(), &SilenceParams::default()) {
                Ok(done) => done.outcome,
                Err(SilenceError::Edit(e)) => return Err(e),
                Err(why) => Outcome { doc_changed: false, selection: sel.clone(), message: Some(format!("Delete Silence: {why}")) },
            },
            ActionId::ZeroInward
            | ActionId::ZeroOutward
            | ActionId::ZeroLeftToLeft
            | ActionId::ZeroLeftToRight
            | ActionId::ZeroRightToLeft
            | ActionId::ZeroRightToRight => self.zero_crossings(id, sel.clone())?,
            _ => return Ok(None),
        };
        Ok(Some(out))
    }
}
