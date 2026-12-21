//! Panel maximize and restore state transitions on `Layout`.

use super::Layout;
use crate::panels::registry::{PanelSet, by_id};

impl Layout {
    /// Maximise a panel, or restore if it already is. Returns whether it is maximised now, or
    /// `None` for an unknown id (or a floating panel: dock it first).
    pub fn toggle_maximize(&mut self, id: &str) -> Option<bool> {
        by_id(id)?;
        if self.is_floating(id) {
            return None;
        }
        if self.maximized.as_deref() == Some(id) {
            self.maximized = None;
            Some(false)
        } else {
            self.activate(id);
            self.maximized = Some(id.to_string());
            Some(true)
        }
    }

    /// The maximised panel, if any, unless it has been hidden since.
    pub fn maximized<'a>(&'a self, set: &PanelSet) -> Option<&'a str> {
        self.maximized.as_deref().filter(|id| set.is_shown(id))
    }

    /// Back to the normal layout.
    pub fn restore(&mut self) {
        self.maximized = None;
    }
}
