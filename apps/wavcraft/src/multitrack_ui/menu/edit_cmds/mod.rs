//! Clip-level edit, trim, split, merge, media, and property menu commands.

mod clipboard;
mod clips;
mod props;

use wavcraft_core::multitrack::soundcraft_model::{ClipId, TrackId};

use crate::multitrack_ui::MtView;
use crate::multitrack_ui::menu::types::MtCmd;

impl MtView {
    /// Execute clip-editing and clip-property commands; returns `Ok(Some(cmd))` for session-level
    /// commands handled by [`Self::run_cmd_inner`].
    pub(in crate::multitrack_ui::menu) fn try_run_edit_cmd(
        &mut self,
        cmd: MtCmd,
        sel: &[ClipId],
        focus: Option<ClipId>,
        track: Option<TrackId>,
        sel_range: Option<(i64, i64)>,
    ) -> Result<Option<MtCmd>, String> {
        if self.mt.is_none() {
            return Err("no session is open".into());
        }
        match cmd {
            MtCmd::EditSource
            | MtCmd::Copy
            | MtCmd::Cut
            | MtCmd::Delete
            | MtCmd::Paste
            | MtCmd::RippleClips
            | MtCmd::RippleTime(_)
            | MtCmd::TrimToSelection
            | MtCmd::TrimInToPlayhead
            | MtCmd::TrimOutToPlayhead
            | MtCmd::BringToFront
            | MtCmd::SendToBack
            | MtCmd::NudgeLeft
            | MtCmd::NudgeRight => self.run_clipboard_and_trim_cmd(cmd, sel, focus, track, sel_range),
            MtCmd::Split
            | MtCmd::SplitAll
            | MtCmd::MergeClips
            | MtCmd::ConvertToUnique
            | MtCmd::SilenceSelection
            | MtCmd::LockInTime
            | MtCmd::Mute
            | MtCmd::ToggleLoop => self.run_clip_struct_cmd(cmd, sel, focus, sel_range),
            MtCmd::MatchClipLoudness
            | MtCmd::InlineRename
            | MtCmd::InlineClipGain
            | MtCmd::OpenClipColor
            | MtCmd::ClipProperties
            | MtCmd::RevealInFiles
            | MtCmd::LinkMedia
            | MtCmd::StretchMode(_)
            | MtCmd::StretchProperties => self.run_clip_props_cmd(cmd, sel, focus),
            other => Ok(Some(other)),
        }
    }
}

/// Convert a [`wavcraft_core::multitrack::MtError`] into a displayable error string.
pub(super) fn mt_err(e: wavcraft_core::multitrack::MtError) -> String {
    e.to_string()
}
