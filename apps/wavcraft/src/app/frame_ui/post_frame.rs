//! Per-frame sample stats, dock drag, panel persistence, and frame timer end.

use crate::app::*;

impl WaveApp {
    /// Updates sample statistics, dock drag state, layout persistence, and frame timers.
    pub(in crate::app) fn frame_ui_post(&mut self, ctx: &egui::Context) {
        if self.face == settings::Face::Studio {
            let current = self.editor.as_ref().map(|e| e.history.current().clone());
            let scope = (!self.selection.is_empty()).then(|| self.selection_range());
            let (scan, nav) = self.stats.ui(ctx, current.as_ref(), scope);
            if scan {
                self.start_stats(ctx);
            }
            if let Some(nav) = nav {
                match self.stats_nav(nav) {
                    Ok(()) => self.error = None,
                    Err(e) => self.error = Some(format!("Sample Statistics: {e}")),
                }
            }
        }
        self.dock_drag(ctx);
        // No panel is under the pointer in the Podcast face, so a key cannot act on a Studio panel.
        self.hover = self.hover_next.filter(|_| self.face == settings::Face::Studio);
        if self.layout_dirty && !ctx.input(|i| i.pointer.any_down()) {
            self.save_panels();
        }
        crate::menu_keys::after_draw(ctx);
        end_escape(ctx);
        self.frame_timer_end();
    }
}
