//! Marquee drag selection and post-lane clip interactions (Razor, Slip, Move, right-drag, trim).

mod marquee;
mod move_slip;
mod right_drop;

use wavcraft_core::multitrack::Multitrack;

use crate::multitrack_ui::state::{FrameActions, FrameMetrics, MtView};

impl MtView {
    /// Apply post-lane clip interactions: Razor split, Slip drag, Move/Alt+drag copy, right-drag +
    /// drop popup, and clip edge trim.
    pub(in crate::multitrack_ui) fn handle_clip_interactions(
        &mut self,
        ui: &egui::Ui,
        ctx: &egui::Context,
        mt: &mut Multitrack,
        fm: &FrameMetrics,
        actions: &mut FrameActions,
    ) {
        self.handle_razor_and_slip(ui, mt, fm, actions);
        self.handle_move_drag(ui, mt, fm, actions);
        self.handle_right_drag(ui, mt, fm);
        self.handle_right_drop_popup(ctx, mt, actions);
        Self::handle_clip_trim(mt, actions);
    }
}
