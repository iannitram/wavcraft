//! Top-level Multitrack editor view state struct (`MtView`).

use std::collections::HashMap;
use std::path::PathBuf;

use egui::Rect;
use wavcraft_core::mtrecord::Recorder;
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{AutoParam, ClipId, SourceId, TrackId};

use crate::mt_rack::MtRackState;

use super::super::clips::SourcePeaks;
use super::super::menu::{
    self, ClipColorForm, InlineGainForm, InlineRenameForm, MatchLoudnessForm, MtRequest, MtSnapshot, OpenFileEntry, SilenceInsertForm,
    StretchPropsForm,
};
use super::super::session::{Replace, SavedMark};
use super::super::transport::Transport;
use super::interaction::{ClipDrag, MarqueeDrag, MtTool, NewDialog, PropsForm, RightClipDrag, RightDropMenu, SlipDrag};
use super::layout::HeaderTab;

/// The Multitrack view's state: the session (if one was made), which view is up, and the small
/// bits of UI state around it.
pub struct MtView {
    pub mt: Option<Multitrack>,
    /// The session as last made, opened or saved (what is not in it is unsaved).
    pub(in crate::multitrack_ui) saved_mark: Option<Box<SavedMark>>,
    /// What waits for the answer to the session's Save / Don't Save / Cancel prompt.
    pub replacing: Option<Replace>,
    /// The next close request comes from a prompt, and is not to ask about the session again.
    pub close_answered: bool,
    /// The session as it was when its prompt was answered for a window close.
    pub(in crate::multitrack_ui) close_answer: Option<Box<SavedMark>>,
    /// The Multitrack editor is the one shown (otherwise the Waveform editor).
    pub show: bool,
    pub(in crate::multitrack_ui) dialog: Option<NewDialog>,
    pub(crate) selected: Option<TrackId>,
    /// The clip the Clip Properties panel is about (f119): its track and id.
    pub(in crate::multitrack_ui) sel_clip: Option<(TrackId, ClipId)>,
    /// The clips picked for an audio type (f123): a click picks one; Shift or Ctrl adds or removes it.
    pub(crate) sel_clips: Vec<ClipId>,
    pub(in crate::multitrack_ui) props: Option<PropsForm>,
    pub(in crate::multitrack_ui) rename: Option<(TrackId, String)>,
    pub message: Option<String>,
    pub transport: Transport,
    /// Where take files are written (f120); the app sets it from the session folder.
    pub take_dir: PathBuf,
    pub(in crate::multitrack_ui) recorder: Option<Recorder>,
    pub(in crate::multitrack_ui) arm_input: usize,
    /// A clip the user asked to edit in the Waveform editor (track, 1-based position); the app
    /// takes it each frame (f116).
    pub edit_request: Option<(TrackId, usize)>,
    pub(crate) px_per_sec: f32,
    pub(in crate::multitrack_ui) import_at: f64,
    pub(in crate::multitrack_ui) sessions_made: u32,
    /// The New Multitrack Session dialog's last folder and (rate, bits, 5.1), offered next time.
    pub(in crate::multitrack_ui) last_new_folder: Option<PathBuf>,
    pub(in crate::multitrack_ui) last_new_format: (u32, u32, bool),
    /// The ruler drag in progress: the time it started at.
    pub(in crate::multitrack_ui) ruler_drag: Option<f64>,
    /// Normalize a mixdown to this peak (menu check box).
    pub mix_normalize: bool,
    /// Tracks whose automation lane is showing, and which parameter (f109).
    pub(in crate::multitrack_ui) lanes: HashMap<TrackId, AutoParam>,
    /// The point being dragged: track, parameter, index.
    pub(in crate::multitrack_ui) dragging: Option<(TrackId, AutoParam, usize)>,
    /// Counts the sessions loaded in place of another (SESSION new or open, File menu); a clip
    /// edit remembers it, so Return refuses to write into a session other than the one it came from (f116, #979).
    pub(in crate::multitrack_ui) session_gen: u64,
    /// Cached per-source amplitude peak envelopes for drawing waveforms inside multitrack clips.
    pub(in crate::multitrack_ui) peak_cache: HashMap<SourceId, SourcePeaks>,
    /// The clip drag in progress (Move tool: left, right and onto other tracks).
    pub(in crate::multitrack_ui) clip_drag: Option<ClipDrag>,
    /// Active clip edge trim: (track, clip, is_start_edge, original edge sample, press x).
    pub(in crate::multitrack_ui) clip_trim: Option<(TrackId, ClipId, bool, i64, f32)>,
    /// Horizontal scroll offset of the timeline scroll area (pixels), synced with the overview navigator.
    pub(crate) scroll_x: f32,
    /// Last measured timeline lane width in points (for navigator and Selection/View readout).
    pub(in crate::multitrack_ui) last_lane_width: f32,
    /// Toggle for showing inline punch in/out controls in the slim multitrack bar.
    pub(in crate::multitrack_ui) show_punch: bool,
    /// Track row and lane rects from the most recent frame, for drag-and-drop targeting.
    pub(crate) last_rows: Vec<(TrackId, Rect, Rect)>,
    /// Outer rect of the multitrack timeline scroll area, as a forgiving fallback drop zone.
    pub(in crate::multitrack_ui) last_canvas_rect: Option<Rect>,
    /// Pointer position when dragging a file (internal or OS) over the multitrack timeline.
    pub drop_hover_pos: Option<egui::Pos2>,
    /// Active track-header mode (`I/O` routing view or `fx` effects view).
    pub(in crate::multitrack_ui) header_tab: HeaderTab,
    /// Per-track custom heights in points (resized by dragging the bottom edge of a track header).
    pub(in crate::multitrack_ui) track_heights: HashMap<TrackId, f32>,
    /// Vertical scroll offset of the track list (pixels): the wheel scrolls it, as in Audition.
    pub(in crate::multitrack_ui) scroll_y: f32,
    /// Last frame's time ruler and overview navigator rects, for the wheel zones.
    pub(in crate::multitrack_ui) last_ruler_rect: Option<Rect>,
    pub(in crate::multitrack_ui) last_nav_rect: Option<Rect>,
    /// A time selection being dragged in a track lane (Time Selection tool): the time it started at.
    pub(in crate::multitrack_ui) lane_drag: Option<f64>,
    /// The Multitrack tool (Move, Razor, Slip, Time Selection, or Marquee).
    pub tool: MtTool,
    /// Undo and redo: full session + clip_types + tempo_meta before each edit.
    pub(in crate::multitrack_ui) undo: Vec<MtSnapshot>,
    pub(in crate::multitrack_ui) redo: Vec<MtSnapshot>,
    pub(in crate::multitrack_ui) undo_gen: u64,
    /// Clips copied with Copy or Cut.
    pub(in crate::multitrack_ui) clipboard: wavcraft_core::multitrack::clip_ops::ClipboardClips,
    /// Groups > Suspend Groups: grouped clips move one by one.
    pub(in crate::multitrack_ui) suspend_groups: bool,
    /// Open modal and inline dialogs.
    pub(in crate::multitrack_ui) session_props: Option<menu::SessionPropsForm>,
    pub(in crate::multitrack_ui) add_tracks: Option<menu::AddTracksForm>,
    pub(in crate::multitrack_ui) match_loudness: Option<MatchLoudnessForm>,
    pub(in crate::multitrack_ui) silence_insert: Option<SilenceInsertForm>,
    pub(in crate::multitrack_ui) stretch_props: Option<StretchPropsForm>,
    pub(in crate::multitrack_ui) clip_color: Option<ClipColorForm>,
    pub(in crate::multitrack_ui) inline_rename: Option<InlineRenameForm>,
    pub(in crate::multitrack_ui) inline_gain: Option<InlineGainForm>,
    /// Active Slip tool drag.
    pub(in crate::multitrack_ui) slip_drag: Option<SlipDrag>,
    /// Active right-button clip drag and pending drop choice menu.
    pub(in crate::multitrack_ui) right_drag: Option<RightClipDrag>,
    pub(in crate::multitrack_ui) right_drop_menu: Option<RightDropMenu>,
    /// Active 2D Marquee selection drag.
    pub(in crate::multitrack_ui) marquee_drag: Option<MarqueeDrag>,
    /// Vertical snap guide line sample position while dragging/trimming/razoring with Snap on.
    pub(in crate::multitrack_ui) snap_guide: Option<i64>,
    /// Last frame's list of open/imported files for `Insert > <file>`.
    pub(in crate::multitrack_ui) last_open_files: Vec<OpenFileEntry>,
    /// Multitrack Track Effects / Clip Effects rack state.
    pub rack: MtRackState,
    /// What the app must do for a menu command (mixdown, reveal, insert open doc, etc.).
    pub request: Option<MtRequest>,
}
