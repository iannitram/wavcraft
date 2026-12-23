//! A click on a Window menu panel entry.

use wavcraft_core::settings::{Face, LayoutStyle};

use super::WaveApp;

impl WaveApp {
    /// The entry of panel `id` now reads `shown`. Unticking a panel that sits behind another tab
    /// brings it to the front instead of closing it; answers true then.
    pub(super) fn choose_panel(&mut self, id: &str, shown: bool) -> bool {
        let docked_tabs = self.face == Face::Studio && self.settings.layout_style == LayoutStyle::Standard;
        let behind =
            !self.layout.is_floating(id) && self.layout.position(id).is_some_and(|(zone, _)| self.layout.active_in(zone, &self.panels) != Some(id));
        if !shown && docked_tabs && behind {
            self.layout.activate(id);
            self.save_panels();
            return true;
        }
        self.set_panel(id, shown);
        false
    }
}
