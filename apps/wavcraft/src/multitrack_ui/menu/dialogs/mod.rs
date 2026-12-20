//! Modal and inline dialog forms for Multitrack menu actions.

mod appearance;
mod clip_ops;
mod forms;
mod session;

use crate::multitrack_ui::MtView;

pub(crate) use forms::{
    AddTracksForm, ClipColorForm, InlineGainForm, InlineRenameForm, MatchLoudnessForm, SessionPropsForm, SilenceInsertForm, StretchPropsForm,
};

impl MtView {
    /// Render all open Multitrack modal and inline dialogs for the current frame.
    pub(crate) fn menu_dialogs(&mut self, ctx: &egui::Context) {
        self.session_props_dialog(ctx);
        self.add_tracks_dialog(ctx);
        self.match_loudness_dialog(ctx);
        self.silence_insert_dialog(ctx);
        self.stretch_props_dialog(ctx);
        self.clip_color_dialog(ctx);
        self.inline_rename_dialog(ctx);
        self.inline_gain_dialog(ctx);
    }
}
