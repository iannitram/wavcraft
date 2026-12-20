//! Core menu command, request, state, and snapshot types for the Multitrack Editor.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use wavcraft_core::multitrack::soundcraft_model::time::Range;
use wavcraft_core::multitrack::soundcraft_model::{ChannelFormat, Clip, ClipId, Session, TrackId};
use wavcraft_core::multitrack::{AudioType, ClipTempo, Multitrack};

/// One open or imported file offered in `Insert > Files` and drag-and-drop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenFileEntry {
    pub name: String,
    pub path: Option<PathBuf>,
    pub doc_idx: Option<usize>,
}

/// Complete Multitrack undo snapshot: session model plus side maps (audio types and clip tempo).
#[derive(Clone, PartialEq)]
pub(crate) struct MtSnapshot {
    pub session: Session,
    pub clip_types: HashMap<ClipId, AudioType>,
    pub tempo_meta: BTreeMap<ClipId, ClipTempo>,
}

impl MtSnapshot {
    pub fn capture(mt: &Multitrack) -> Self {
        let (clip_types, tempo_meta) = mt.snapshot_extras();
        Self { session: mt.session.clone(), clip_types, tempo_meta }
    }

    pub fn matches(&self, mt: &Multitrack) -> bool {
        let (ct, tm) = mt.snapshot_extras();
        self.session == mt.session && self.clip_types == ct && self.tempo_meta == tm
    }
}

/// Where Ripple Delete > Time Selection cuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RippleScope {
    SelectedClips,
    AllTracks,
    SelectedTrack,
}

/// What Mixdown Session to New File, Export Mixdown and Bounce To New Track take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MixScope {
    TimeSelection,
    EntireSession,
    SelectedClips,
    SelectedTrack,
    SelectedClipsInTimeSelection,
}

/// Marker types offered in the Marker submenu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MtMarkerKind {
    Cue,
    Subclip,
    CdTrack,
    CartTimer,
}

/// A command from a Multitrack right-click menu (or its shortcut / top menu bar).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum MtCmd {
    EditSource,
    Cut,
    Copy,
    Paste,
    Delete,
    RippleClips,
    RippleTime(RippleScope),
    TrimToSelection,
    TrimInToPlayhead,
    TrimOutToPlayhead,
    BringToFront,
    SendToBack,
    NudgeLeft,
    NudgeRight,
    Split,
    SplitAll,
    MergeClips,
    ConvertToUnique,
    SilenceSelection,
    MatchClipLoudness,
    InlineRename,
    InlineClipGain,
    OpenClipColor,
    ClipProperties,
    LockInTime,
    ToggleLoop,
    Mute,
    RevealInFiles,
    LinkMedia,
    StretchMode(bool),
    StretchProperties,
    SelectAll,
    DeselectAll,
    AllClipsInTrack,
    NextClipInTrack,
    ClipsToEndOfTrack,
    ClipsToStartOfSession,
    ClipsToEndOfSession,
    ClipsOfType(AudioType),
    SelectViewTime,
    SelectAllTime,
    SelectAroundClips,
    ClearTimeSelection,
    GroupClips,
    SuspendGroups,
    RemoveFromGroup,
    Ungroup,
    AddTrack(ChannelFormat),
    AddBus(ChannelFormat),
    AddVideoTrack,
    AddTracks,
    DeleteEmptyTracks,
    DeleteSelectedTrack,
    DuplicateSelectedTrack,
    InsertSilence,
    InsertFiles,
    InsertDocument,
    InsertOpenEntry(usize),
    AddMarker(MtMarkerKind),
    Mixdown(MixScope),
    ExportMixdown(MixScope),
    Bounce(MixScope),
    SessionProperties,
}

impl MtCmd {
    /// Whether the command can change the session immediately (so an undo step is kept for it).
    pub(super) fn edits(&self) -> bool {
        !matches!(
            self,
            MtCmd::EditSource
                | MtCmd::Copy
                | MtCmd::ClipProperties
                | MtCmd::InlineRename
                | MtCmd::InlineClipGain
                | MtCmd::OpenClipColor
                | MtCmd::MatchClipLoudness
                | MtCmd::StretchProperties
                | MtCmd::RevealInFiles
                | MtCmd::LinkMedia
                | MtCmd::InsertSilence
                | MtCmd::InsertFiles
                | MtCmd::InsertOpenEntry(_)
                | MtCmd::SelectAll
                | MtCmd::DeselectAll
                | MtCmd::AllClipsInTrack
                | MtCmd::NextClipInTrack
                | MtCmd::ClipsToEndOfTrack
                | MtCmd::ClipsToStartOfSession
                | MtCmd::ClipsToEndOfSession
                | MtCmd::ClipsOfType(_)
                | MtCmd::SuspendGroups
                | MtCmd::AddTracks
                | MtCmd::Mixdown(_)
                | MtCmd::ExportMixdown(_)
                | MtCmd::SessionProperties
        )
    }
}

/// A Multitrack request only the app can carry out.
#[derive(Clone, Debug, PartialEq)]
pub enum MtRequest {
    Mixdown { selected_only: bool, range: Option<(i64, i64)>, export: bool },
    RevealInFiles(String),
    FocusEffectsRack,
    InsertOpenDoc { doc_idx: usize, track: TrackId, at_secs: f64 },
    OpenClipRackSlot(usize),
}

/// What the menus need to know to grey out what does not apply.
#[derive(Clone, Debug, Default)]
pub(crate) struct MenuState {
    pub clipboard: bool,
    pub time_selection: bool,
    pub selected_clips: usize,
    pub selected_audio_same_track: bool,
    pub selected_grouped: bool,
    pub any_groups: bool,
    pub groups_suspended: bool,
    pub track: bool,
    pub track_clips: bool,
    pub any_clips: bool,
    pub under_playhead: bool,
    pub doc_name: Option<String>,
    pub open_files: Vec<OpenFileEntry>,
}

/// The clip a clip menu is about.
#[derive(Clone, Debug, Default)]
pub(crate) struct ClipFacts {
    pub audio: bool,
    pub muted: bool,
    pub locked: bool,
    pub looped: bool,
    pub stretched: bool,
    pub grouped: bool,
    pub playhead_inside: bool,
    pub selection_overlaps: bool,
}

/// The facts a clip menu needs about a clip, with the playhead and the time selection.
pub(crate) fn facts(c: &Clip, playhead: i64, sel: Range) -> ClipFacts {
    ClipFacts {
        audio: c.is_audio(),
        muted: c.muted,
        locked: c.time_locked,
        looped: c.loop_id.is_some(),
        stretched: (c.stretch - 1.0).abs() > 1e-4,
        grouped: c.group.is_some(),
        playhead_inside: c.start < playhead && c.end() > playhead,
        selection_overlaps: sel.end > sel.start && c.start < sel.end && c.end() > sel.start,
    }
}

pub(super) fn soundcraft_range(a: i64, b: i64) -> Range {
    Range::new(a.min(b), a.max(b))
}
