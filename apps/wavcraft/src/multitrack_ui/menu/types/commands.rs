//! Multitrack menu command enums, edit classification, and app-level request types.

use wavcraft_core::multitrack::AudioType;
use wavcraft_core::multitrack::soundcraft_model::{ChannelFormat, TrackId};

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
    pub(in crate::multitrack_ui::menu) fn edits(&self) -> bool {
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
