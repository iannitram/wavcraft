//! Tool selection, drag/drop interaction state, and dialog form structs.

use wavcraft_core::multitrack::soundcraft_model::{ClipId, TrackId};

use super::super::session::SavedMark;

/// The Multitrack Editor's tool: Move (V), Razor (R), Slip (Y), Time Selection (T), or Marquee.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MtTool {
    #[default]
    Move,
    Razor,
    Slip,
    TimeSelection,
    Marquee,
}

/// A clip being dragged with the Move tool (or Alt+dragged copy).
#[derive(Clone, Debug)]
pub(in crate::multitrack_ui) struct ClipDrag {
    /// The clip under the pointer when the drag began, and its track then.
    pub(in crate::multitrack_ui) clip: ClipId,
    pub(in crate::multitrack_ui) track: TrackId,
    /// Where the press was (the clips follow the pointer from there).
    pub(in crate::multitrack_ui) press: egui::Pos2,
    /// Original start and length of the focus clip (for snapping both edges).
    pub(in crate::multitrack_ui) focus_start: i64,
    pub(in crate::multitrack_ui) focus_len: i64,
    /// Every clip that moves (its group too, unless groups are suspended), with its track and
    /// start when the drag began.
    pub(in crate::multitrack_ui) moving: Vec<(ClipId, TrackId, i64)>,
}

/// A clip being slipped with the Slip tool (Y): shifts `source_offset` within fixed clip bounds.
#[derive(Clone, Debug)]
pub(in crate::multitrack_ui) struct SlipDrag {
    pub(in crate::multitrack_ui) clip: ClipId,
    pub(in crate::multitrack_ui) press_x: f32,
    pub(in crate::multitrack_ui) orig_offset: i64,
    pub(in crate::multitrack_ui) max_offset: i64,
}

/// Right-button drag on a clip: shows a ghost preview and opens Move/Copy/Copy Unique on release.
#[derive(Clone, Debug)]
pub(in crate::multitrack_ui) struct RightClipDrag {
    pub(in crate::multitrack_ui) track: TrackId,
    pub(in crate::multitrack_ui) clips: Vec<ClipId>,
    pub(in crate::multitrack_ui) press: egui::Pos2,
    pub(in crate::multitrack_ui) cur: egui::Pos2,
    pub(in crate::multitrack_ui) active: bool,
    pub(in crate::multitrack_ui) focus_start: i64,
    pub(in crate::multitrack_ui) focus_len: i64,
    pub(in crate::multitrack_ui) target_track: TrackId,
    pub(in crate::multitrack_ui) target_delta: i64,
}

/// Pending drop choice popup after releasing a right-drag.
#[derive(Clone, Debug)]
pub(in crate::multitrack_ui) struct RightDropMenu {
    pub(in crate::multitrack_ui) pos: egui::Pos2,
    pub(in crate::multitrack_ui) clips: Vec<ClipId>,
    pub(in crate::multitrack_ui) orig_track: TrackId,
    pub(in crate::multitrack_ui) target_track: TrackId,
    pub(in crate::multitrack_ui) delta_samples: i64,
}

/// Active 2D marquee rectangle selection across tracks and time.
#[derive(Clone, Debug)]
pub(in crate::multitrack_ui) struct MarqueeDrag {
    pub(in crate::multitrack_ui) origin: egui::Pos2,
    pub(in crate::multitrack_ui) cur: egui::Pos2,
}

/// File › New › Multitrack Session…: the fields being typed.
pub struct NewDialog {
    pub(in crate::multitrack_ui) name: String,
    /// Where the session file is made (as Audition does on OK); empty keeps it unsaved.
    pub(in crate::multitrack_ui) folder: String,
    pub(in crate::multitrack_ui) rate: u32,
    pub(in crate::multitrack_ui) bits: u32,
    pub(in crate::multitrack_ui) five_one: bool,
    /// The name field takes the keyboard on the dialog's first frame.
    pub(in crate::multitrack_ui) focus_name: bool,
    /// The session behind the dialog as it was when last asked about.
    pub(in crate::multitrack_ui) opened_on: Option<Box<SavedMark>>,
}

/// The Clip Properties panel's fields while it is open (f119); tempo fields are text so a
/// half-typed number is not lost, and empty means "not set".
pub(in crate::multitrack_ui) struct PropsForm {
    pub(in crate::multitrack_ui) track: TrackId,
    pub(in crate::multitrack_ui) clip: ClipId,
    pub(in crate::multitrack_ui) name: String,
    pub(in crate::multitrack_ui) gain: f32,
    pub(in crate::multitrack_ui) fade_in_ms: f32,
    pub(in crate::multitrack_ui) fade_out_ms: f32,
    pub(in crate::multitrack_ui) muted: bool,
    pub(in crate::multitrack_ui) locked: bool,
    pub(in crate::multitrack_ui) bpm: String,
    pub(in crate::multitrack_ui) beats: String,
    pub(in crate::multitrack_ui) key: String,
}
