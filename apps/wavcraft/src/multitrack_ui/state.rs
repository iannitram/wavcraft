//! State types, layout constants, and drag/dialog structs for the Multitrack editor view.

use std::collections::HashMap;
use std::path::PathBuf;

use egui::Rect;
use wavcraft_core::mtrecord::Recorder;
use wavcraft_core::multitrack::soundcraft_model::{AutoParam, BusId, ClipId, SourceId, TrackId};
use wavcraft_core::multitrack::{MtError, Multitrack};

use crate::mt_rack::MtRackState;
use crate::theme;

use super::clips::SourcePeaks;
use super::menu::{
    self, ClipColorForm, InlineGainForm, InlineRenameForm, MatchLoudnessForm, MtRequest, MtSnapshot, OpenFileEntry, SilenceInsertForm,
    StretchPropsForm,
};
use super::transport::Transport;

/// The track-header column's width (`theme::metrics().multitrack_header_width`).
pub(super) fn header_w() -> f32 {
    theme::metrics().multitrack_header_width
}

/// A track's height before it is resized (`theme::metrics().multitrack_row_height`).
pub(super) fn row_h() -> f32 {
    theme::metrics().multitrack_row_height
}

/// The shortest a track gets: one row of header (name, M, S, R, I), as Audition's smallest.
pub(super) const MIN_ROW_H: f32 = 40.0;
pub(super) const MAX_ROW_H: f32 = 480.0;
/// The height of one row of track-header controls, spacing included.
pub(super) const HEADER_ROW_H: f32 = 22.0;

/// The time ruler's height (`theme::metrics().multitrack_ruler_height`).
pub(super) fn ruler_h() -> f32 {
    theme::metrics().multitrack_ruler_height
}

pub(super) const HSCROLL_H: f32 = 12.0;
pub(super) const SNAP_PX: f32 = 8.0;
pub(super) const PEAK_BINS_PER_SEC: f32 = 250.0;

/// The sample rates the New Multitrack Session dialog lists, as Audition's does.
pub(super) const DIALOG_RATES: [u32; 13] = [192_000, 176_400, 96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 22_050, 16_000, 11_025, 8_000, 6_000];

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
pub(super) struct ClipDrag {
    /// The clip under the pointer when the drag began, and its track then.
    pub(super) clip: ClipId,
    pub(super) track: TrackId,
    /// Where the press was (the clips follow the pointer from there).
    pub(super) press: egui::Pos2,
    /// Original start and length of the focus clip (for snapping both edges).
    pub(super) focus_start: i64,
    pub(super) focus_len: i64,
    /// Every clip that moves (its group too, unless groups are suspended), with its track and
    /// start when the drag began.
    pub(super) moving: Vec<(ClipId, TrackId, i64)>,
}

/// A clip being slipped with the Slip tool (Y): shifts `source_offset` within fixed clip bounds.
#[derive(Clone, Debug)]
pub(super) struct SlipDrag {
    pub(super) clip: ClipId,
    pub(super) press_x: f32,
    pub(super) orig_offset: i64,
    pub(super) max_offset: i64,
}

/// Right-button drag on a clip: shows a ghost preview and opens Move/Copy/Copy Unique on release.
#[derive(Clone, Debug)]
pub(super) struct RightClipDrag {
    pub(super) track: TrackId,
    pub(super) clips: Vec<ClipId>,
    pub(super) press: egui::Pos2,
    pub(super) cur: egui::Pos2,
    pub(super) active: bool,
    pub(super) focus_start: i64,
    pub(super) focus_len: i64,
    pub(super) target_track: TrackId,
    pub(super) target_delta: i64,
}

/// Pending drop choice popup after releasing a right-drag.
#[derive(Clone, Debug)]
pub(super) struct RightDropMenu {
    pub(super) pos: egui::Pos2,
    pub(super) clips: Vec<ClipId>,
    pub(super) orig_track: TrackId,
    pub(super) target_track: TrackId,
    pub(super) delta_samples: i64,
}

/// Active 2D marquee rectangle selection across tracks and time.
#[derive(Clone, Debug)]
pub(super) struct MarqueeDrag {
    pub(super) origin: egui::Pos2,
    pub(super) cur: egui::Pos2,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum HeaderTab {
    #[default]
    Fx,
    Io,
}

/// File › New › Multitrack Session…: the fields being typed.
pub struct NewDialog {
    pub(super) name: String,
    /// Where the session file is made (as Audition does on OK); empty keeps it unsaved.
    pub(super) folder: String,
    pub(super) rate: u32,
    pub(super) bits: u32,
    pub(super) five_one: bool,
    /// The name field takes the keyboard on the dialog's first frame.
    pub(super) focus_name: bool,
}

/// The Clip Properties panel's fields while it is open (f119); tempo fields are text so a
/// half-typed number is not lost, and empty means "not set".
pub(super) struct PropsForm {
    pub(super) track: TrackId,
    pub(super) clip: ClipId,
    pub(super) name: String,
    pub(super) gain: f32,
    pub(super) fade_in_ms: f32,
    pub(super) fade_out_ms: f32,
    pub(super) muted: bool,
    pub(super) locked: bool,
    pub(super) bpm: String,
    pub(super) beats: String,
    pub(super) key: String,
}

/// Per-frame timeline layout and playback coordinates shared across ruler, header, lane, and clip helpers.
#[derive(Clone, Copy)]
pub(super) struct FrameMetrics {
    pub(super) avail_w: f32,
    pub(super) avail_lane_w: f32,
    pub(super) content_w: f32,
    pub(super) max_scroll_x: f32,
    pub(super) rate_hz: f64,
    pub(super) pps: f32,
    pub(super) scroll_x: f32,
    pub(super) ph_samples: i64,
    pub(super) snap_enabled: bool,
}

/// Deferred mutations collected while drawing tracks and clips, applied once the track loop finishes.
#[derive(Default)]
pub(super) struct FrameActions {
    pub(super) remove: Option<TrackId>,
    pub(super) drag_begin: Option<(ClipId, TrackId, egui::Pos2, bool)>,
    pub(super) slip_begin: Option<(ClipId, f32)>,
    pub(super) razor_split: Option<(TrackId, ClipId, i64, bool)>,
    pub(super) trim_ended: bool,
    pub(super) vol_drag_ended: bool,
    pub(super) route_track: Option<(TrackId, Option<BusId>)>,
    pub(super) trim_clip_to: Option<(TrackId, ClipId, bool, i64)>,
    pub(super) focus_fx_track: Option<TrackId>,
    pub(super) failure: Option<String>,
    pub(super) pending: Option<menu::MtCmd>,
}

/// The Multitrack view's state: the session (if one was made), which view is up, and the small
/// bits of UI state around it.
pub struct MtView {
    pub mt: Option<Multitrack>,
    /// The Multitrack editor is the one shown (otherwise the Waveform editor).
    pub show: bool,
    pub(super) dialog: Option<NewDialog>,
    pub(crate) selected: Option<TrackId>,
    /// The clip the Clip Properties panel is about (f119): its track and id.
    pub(super) sel_clip: Option<(TrackId, ClipId)>,
    /// The clips picked for an audio type (f123): a click picks one; Shift or Ctrl adds or removes it.
    pub(crate) sel_clips: Vec<ClipId>,
    pub(super) props: Option<PropsForm>,
    pub(super) rename: Option<(TrackId, String)>,
    pub message: Option<String>,
    pub transport: Transport,
    /// Where take files are written (f120); the app sets it from the session folder.
    pub take_dir: PathBuf,
    pub(super) recorder: Option<Recorder>,
    pub(super) arm_input: usize,
    /// A clip the user asked to edit in the Waveform editor (track, 1-based position); the app
    /// takes it each frame (f116).
    pub edit_request: Option<(TrackId, usize)>,
    pub(crate) px_per_sec: f32,
    pub(super) import_at: f64,
    pub(super) sessions_made: u32,
    /// The New Multitrack Session dialog's last folder and (rate, bits, 5.1), offered next time.
    pub(super) last_new_folder: Option<PathBuf>,
    pub(super) last_new_format: (u32, u32, bool),
    /// The ruler drag in progress: the time it started at.
    pub(super) ruler_drag: Option<f64>,
    /// Normalize a mixdown to this peak (menu check box).
    pub mix_normalize: bool,
    /// Tracks whose automation lane is showing, and which parameter (f109).
    pub(super) lanes: HashMap<TrackId, AutoParam>,
    /// The point being dragged: track, parameter, index.
    pub(super) dragging: Option<(TrackId, AutoParam, usize)>,
    /// Counts the sessions loaded in place of another (SESSION new or open, File menu); a clip
    /// edit remembers it, so Return refuses to write into a session other than the one it came from (f116, #979).
    pub(super) session_gen: u64,
    /// Cached per-source amplitude peak envelopes for drawing waveforms inside multitrack clips.
    pub(super) peak_cache: HashMap<SourceId, SourcePeaks>,
    /// The clip drag in progress (Move tool: left, right and onto other tracks).
    pub(super) clip_drag: Option<ClipDrag>,
    /// Active clip edge trim: (track, clip, is_start_edge, original edge sample, press x).
    pub(super) clip_trim: Option<(TrackId, ClipId, bool, i64, f32)>,
    /// Horizontal scroll offset of the timeline scroll area (pixels), synced with the overview navigator.
    pub(crate) scroll_x: f32,
    /// Last measured timeline lane width in points (for navigator and Selection/View readout).
    pub(super) last_lane_width: f32,
    /// Toggle for showing inline punch in/out controls in the slim multitrack bar.
    pub(super) show_punch: bool,
    /// Track row and lane rects from the most recent frame, for drag-and-drop targeting.
    pub(crate) last_rows: Vec<(TrackId, Rect, Rect)>,
    /// Outer rect of the multitrack timeline scroll area, as a forgiving fallback drop zone.
    pub(super) last_canvas_rect: Option<Rect>,
    /// Pointer position when dragging a file (internal or OS) over the multitrack timeline.
    pub drop_hover_pos: Option<egui::Pos2>,
    /// Active track-header mode (`I/O` routing view or `fx` effects view).
    pub(super) header_tab: HeaderTab,
    /// Per-track custom heights in points (resized by dragging the bottom edge of a track header).
    pub(super) track_heights: HashMap<TrackId, f32>,
    /// Vertical scroll offset of the track list (pixels): the wheel scrolls it, as in Audition.
    pub(super) scroll_y: f32,
    /// Last frame's time ruler and overview navigator rects, for the wheel zones.
    pub(super) last_ruler_rect: Option<Rect>,
    pub(super) last_nav_rect: Option<Rect>,
    /// A time selection being dragged in a track lane (Time Selection tool): the time it started at.
    pub(super) lane_drag: Option<f64>,
    /// The Multitrack tool (Move, Razor, Slip, Time Selection, or Marquee).
    pub tool: MtTool,
    /// Undo and redo: full session + clip_types + tempo_meta before each edit.
    pub(super) undo: Vec<MtSnapshot>,
    pub(super) redo: Vec<MtSnapshot>,
    pub(super) undo_gen: u64,
    /// Clips copied with Copy or Cut.
    pub(super) clipboard: wavcraft_core::multitrack::clip_ops::ClipboardClips,
    /// Groups > Suspend Groups: grouped clips move one by one.
    pub(super) suspend_groups: bool,
    /// Open modal and inline dialogs.
    pub(super) session_props: Option<menu::SessionPropsForm>,
    pub(super) add_tracks: Option<menu::AddTracksForm>,
    pub(super) match_loudness: Option<MatchLoudnessForm>,
    pub(super) silence_insert: Option<SilenceInsertForm>,
    pub(super) stretch_props: Option<StretchPropsForm>,
    pub(super) clip_color: Option<ClipColorForm>,
    pub(super) inline_rename: Option<InlineRenameForm>,
    pub(super) inline_gain: Option<InlineGainForm>,
    /// Active Slip tool drag.
    pub(super) slip_drag: Option<SlipDrag>,
    /// Active right-button clip drag and pending drop choice menu.
    pub(super) right_drag: Option<RightClipDrag>,
    pub(super) right_drop_menu: Option<RightDropMenu>,
    /// Active 2D Marquee selection drag.
    pub(super) marquee_drag: Option<MarqueeDrag>,
    /// Vertical snap guide line sample position while dragging/trimming/razoring with Snap on.
    pub(super) snap_guide: Option<i64>,
    /// Last frame's list of open/imported files for `Insert > <file>`.
    pub(super) last_open_files: Vec<OpenFileEntry>,
    /// Multitrack Track Effects / Clip Effects rack state.
    pub rack: MtRackState,
    /// What the app must do for a menu command (mixdown, reveal, insert open doc, etc.).
    pub request: Option<MtRequest>,
}

impl Default for MtView {
    fn default() -> Self {
        MtView {
            mt: None,
            show: false,
            dialog: None,
            selected: None,
            sel_clip: None,
            sel_clips: Vec::new(),
            props: None,
            rename: None,
            message: None,
            transport: Transport::default(),
            take_dir: std::env::temp_dir().join("wavcraft-takes"),
            recorder: None,
            arm_input: 1,
            edit_request: None,
            px_per_sec: 32.0,
            import_at: 0.0,
            sessions_made: 0,
            last_new_folder: None,
            last_new_format: (48_000, 32, false),
            ruler_drag: None,
            mix_normalize: false,
            lanes: HashMap::new(),
            dragging: None,
            session_gen: 0,
            peak_cache: HashMap::new(),
            clip_drag: None,
            clip_trim: None,
            scroll_x: 0.0,
            last_lane_width: 800.0,
            show_punch: false,
            last_rows: Vec::new(),
            last_canvas_rect: None,
            drop_hover_pos: None,
            header_tab: HeaderTab::Fx,
            track_heights: HashMap::new(),
            scroll_y: 0.0,
            last_ruler_rect: None,
            last_nav_rect: None,
            lane_drag: None,
            tool: MtTool::Move,
            undo: Vec::new(),
            redo: Vec::new(),
            undo_gen: 0,
            clipboard: Vec::new(),
            suspend_groups: false,
            session_props: None,
            add_tracks: None,
            match_loudness: None,
            silence_insert: None,
            stretch_props: None,
            clip_color: None,
            inline_rename: None,
            inline_gain: None,
            slip_drag: None,
            right_drag: None,
            right_drop_menu: None,
            marquee_drag: None,
            snap_guide: None,
            last_open_files: Vec::new(),
            rack: MtRackState::default(),
            request: None,
        }
    }
}

pub(super) fn note(failure: &mut Option<String>, r: Result<(), MtError>) {
    if let Err(e) = r {
        *failure = Some(e.to_string());
    }
}
