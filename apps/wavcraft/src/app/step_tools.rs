//! What the Podcast face offers: when each step tool can run, and which editor tools apply.

use wavcraft_core::actions::ActionId;
use wavcraft_core::settings::Face;

use super::{Tool, WaveApp};

impl WaveApp {
    /// Why the step tool `name` cannot run now, or `None` when it can.
    pub(super) fn step_tool_blocked(&self, name: &str) -> Option<&'static str> {
        const NO_FILE: &str = "Open a file or record one first";
        let busy = self.running.is_some() || self.saving.is_some();
        match name {
            "record.start" if self.rec.is_active() => Some("Already recording"),
            "record.start" if busy || self.opening.is_some() => Some("Wait for the current job to finish"),
            "record.start" => None,
            "record.stop" => (!self.rec.is_active()).then_some("Nothing is recording"),
            _ if self.editor.is_none() => Some(NO_FILE),
            _ if busy || (name == "match.run" && self.matcher.animating()) => Some("Wait for the current job to finish"),
            "edit.delete" | "edit.silence" => {
                let id = if name == "edit.delete" { ActionId::Delete } else { ActionId::Silence };
                let sel = self.selection_range();
                let enabled = self.editor.as_ref().is_some_and(|e| e.enabled(id, &sel));
                (self.selection.is_empty() || !enabled).then_some("Select some audio first")
            }
            "match.run" => self.edit_lock(),
            _ => None,
        }
    }

    /// The Podcast face has no spectral display, so its two selection tools are not offered there;
    /// one still active falls back to Time Selection.
    pub(super) fn tool_fits_face(&mut self, tool: Tool) -> bool {
        let spectral = |t| matches!(t, Tool::Marquee | Tool::Lasso);
        if self.face == Face::Podcast && spectral(self.tool) {
            self.tool = Tool::Select;
        }
        !(self.face == Face::Podcast && spectral(tool))
    }
}
