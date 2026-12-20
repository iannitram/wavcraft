//! State structs for Multitrack modal and inline dialog forms.

use wavcraft_core::multitrack::soundcraft_model::{ChannelFormat, ClipId, TrackId};

/// The Session Properties dialog's fields while it is open.
pub(crate) struct SessionPropsForm {
    pub(in crate::multitrack_ui::menu) name: String,
    pub(in crate::multitrack_ui::menu) tempo: f64,
    pub(in crate::multitrack_ui::menu) beats: u32,
    pub(in crate::multitrack_ui::menu) beat_unit: u32,
}

/// The Add Tracks dialog's fields while it is open.
pub(crate) struct AddTracksForm {
    pub(in crate::multitrack_ui::menu) count: u32,
    pub(in crate::multitrack_ui::menu) format: ChannelFormat,
    pub(in crate::multitrack_ui::menu) bus: bool,
}

/// Clip > Match Clip Loudness dialog state.
pub(crate) struct MatchLoudnessForm {
    pub(in crate::multitrack_ui::menu) clips: Vec<ClipId>,
    pub(in crate::multitrack_ui::menu) target_lufs: f64,
}

/// Insert > Silence dialog state.
pub(crate) struct SilenceInsertForm {
    pub(in crate::multitrack_ui::menu) track: TrackId,
    pub(in crate::multitrack_ui::menu) at_secs: f64,
    pub(in crate::multitrack_ui::menu) duration_secs: f64,
}

/// Stretch > Stretch Properties dialog state.
pub(crate) struct StretchPropsForm {
    pub(in crate::multitrack_ui::menu) clip: ClipId,
    pub(in crate::multitrack_ui::menu) ratio_pct: f64,
    pub(in crate::multitrack_ui::menu) base_secs: f64,
}

/// Clip/Group Color full picker dialog state.
pub(crate) struct ClipColorForm {
    pub(in crate::multitrack_ui::menu) clips: Vec<ClipId>,
    pub(in crate::multitrack_ui::menu) rgb: [u8; 3],
}

/// Inline Clip Rename popover state.
pub(crate) struct InlineRenameForm {
    pub(in crate::multitrack_ui::menu) clip: ClipId,
    pub(in crate::multitrack_ui::menu) name: String,
    pub(in crate::multitrack_ui::menu) focus: bool,
}

/// Inline Clip Gain popover state (`Shift+G`).
pub(crate) struct InlineGainForm {
    pub(in crate::multitrack_ui::menu) clips: Vec<ClipId>,
    pub(in crate::multitrack_ui::menu) gain_db: f32,
    pub(in crate::multitrack_ui::menu) checkpointed: bool,
}
