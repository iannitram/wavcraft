/// An action's id, as the menu, the keys and the control channel name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionId {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    /// Set Current Clipboard 1 to 5: Cut, Copy and Paste use the current one.
    Clipboard1,
    Clipboard2,
    Clipboard3,
    Clipboard4,
    Clipboard5,
    CopyToNew,
    PasteToNew,
    CloseAll,
    SaveAll,
    Delete,
    Silence,
    Crop,
    /// Edit > Delete Silence: shorten every long silent stretch to its default keep length.
    DeleteSilence,
    SelectAll,
    DeselectAll,
    ClearTimeSelection,
    LeftChannel,
    RightChannel,
    BothChannels,
    SelectCurrentView,
    SelectToStart,
    SelectToEnd,
    InsertSilence,
    InsertFile,
    CursorToStart,
    CursorToEnd,
    /// Move Playhead to Previous / Next (C5.2, Alt+Left / Alt+Right): the window runs them (C5.3).
    PlayheadPrev,
    PlayheadNext,
    SetIn,
    SetOut,
    ZoomIn,
    ZoomOut,
    ZoomToSelection,
    ZoomOutFull,
    ViewSyncSelection,
    ViewSyncZoom,
    ViewSyncPlayhead,
    /// The interface's face (M1.4): the View menu's radio entries and the toolbar switch.
    ViewFaceStudio,
    ViewFacePodcast,
    ToolSelect,
    ToolHand,
    ToolZoom,
    /// The Marquee tool (B135): drags a time x frequency rectangle on the spectral display.
    ToolMarquee,
    /// The Lasso tool (C4.6): drags a free-form outline on the spectral display.
    ToolLasso,
    ZoomAmpIn,
    ZoomAmpOut,
    ZoomAmpReset,
    /// Zoom In keeping the selection start (or end) where it is on screen (f69).
    ZoomInAtIn,
    ZoomInAtOut,
    ZoomPreset1,
    ZoomPreset2,
    ZoomPreset3,
    ZoomPreset4,
    ZoomPreset5,
    /// Spectral display resolution (FFT length) up or down, a step along the Preferences page's list.
    SpectralResolutionUp,
    SpectralResolutionDown,
    /// Spectral display one step more logarithmic (B2.3).
    SpectralScaleMoreLog,
    /// Spectral display one step more linear (B2.3).
    SpectralScaleMoreLinear,
    /// Spectral display fully logarithmic (B2.3).
    SpectralScaleFullLog,
    /// Spectral display fully linear (B2.3).
    SpectralScaleFullLinear,
    /// Spectral Frequency Display on or off (the window flips the 'spectral' panel).
    ViewSpectralToggle,
    ChannelsLayered,
    ChannelsStacked,
    ZeroInward,
    ZeroOutward,
    ZeroLeftToLeft,
    ZeroLeftToRight,
    ZeroRightToLeft,
    ZeroRightToRight,
    RepeatLast,
    RepeatLastDialog,
    /// Edit › Convert Sample Type… (A161): opens the window's dialog, then `convert::convert`.
    ConvertSampleType,
    /// Edit › Interpret Sample Rate… (A162): opens the window's dialog, then `convert::interpret_rate`.
    InterpretSampleRate,
    /// View › Snapping on or off (Audition's default key S).
    SnapToggle,
    /// Snap to zero crossings on or off (f09).
    SnapZeroToggle,
    /// Snap to the ruler's major ticks on or off (f49).
    SnapRulerCoarseToggle,
    /// Snap to the ruler's minor ticks on or off (f49).
    SnapRulerFineToggle,
    /// Snap to selection edges and the cursor on or off (f49).
    SnapEdgesToggle,
    /// Snap to markers on or off (f59).
    SnapMarkersToggle,
    /// Enable or disable channel `n` (0-based): edits and the selection act on enabled ones.
    ToggleChannel(u8),
    /// Window > Meter Input Signal (f56): the Levels panel shows the input device while idle.
    MeterInputToggle,
    /// Arm the input monitor meter (on, never off): input peak and clip, nothing recorded.
    MeterInputArm,
    /// Window > Mic Check...
    MicCheck,
    /// Capture Noise Print: learn the selection's noise spectrum (kept for the session).
    CaptureNoisePrint,
    /// Diagnostics › DeClipper (B045): scan and repair clipped peaks.
    DeClip,
    /// Diagnostics › DeClicker (B046): scan and repair clicks and pops.
    DeClick,
    /// Diagnostics › Automatic Click Remover (B072): detect and repair in one command.
    AutoClick,
    /// A registered effect: its index in [`crate::effects::all`].
    Effect(u16),
    // The one-shot effects (B002), on the selection or the whole file.
    Reverse,
    Amplify,
    Normalize,
    FadeInLinear,
    FadeInCosine,
    FadeOutLinear,
    FadeOutCosine,
    /// Window › Sample Statistics: show the panel.
    StatsShow,
    /// The panel's navigation: cursor to the peak, to the next / previous possibly clipped run.
    StatsGotoPeak,
    StatsNextClip,
    StatsPrevClip,
    /// Effects › Run Episode Check (K1): scan the whole file on a worker thread; the window runs it.
    EpisodeCheck,
    /// Findings navigation (K3.2): move to the next / previous finding.
    CheckNext,
    CheckPrev,
    /// Transcribe the open file on a worker thread (L1.11).
    TranscriptRun,
    /// Find in transcript (L5.4).
    TranscriptFind,
    /// Next transcript match (L5.4).
    TranscriptFindNext,
    /// Previous transcript match (L5.4).
    TranscriptFindPrev,
    /// Export transcript as plain text (L5.4).
    TranscriptExportText,
    /// Export transcript as SubRip subtitles (L5.4).
    TranscriptExportSrt,
    TimeDecimal,
    TimeCompact,
    TimeSamples,
    TimeSmpte24,
    TimeSmpte25,
    TimeSmpte2997Df,
    TimeSmpte2997Ndf,
    TimeSmpte30,
    TimeSmpte5994,
    TimeCustom,
    TimeCd75,
    TimeBarsBeats,
    EditTempo,
    SnapFrames,
    MarkerAdd,
    MarkerNext,
    MarkerPrev,
    MarkerDelete,
    MarkerToRange,
    MarkerToPoint,
    ExtractChannels,
    ExportRanges,
    GotoTime,
    /// Transport (task f23): all run in the window.
    Play,
    Pause,
    Stop,
    ToggleLoop,
    ToggleSkipSelection,
    ToggleReturnOnStop,
    ToggleAutoScroll,
    FollowPage,
    FollowCenter,
    /// Transport (task f36).
    Rewind,
    FastForward,
    ToggleRoll,
    /// The JKL shuttle (I3.4): J, K and L; the window calls `shuttle_key`.
    ShuttleBack,
    ShuttleStop,
    ShuttleForward,
    /// Window > Match Loudness: show or hide the panel (Alt+5).
    ToggleMatchPanel,
    /// Window > Maximize Active Frame: maximise or restore the panel under the pointer (Backtick, I3.5; Audition acts on the active frame).
    WindowMaximizePanel,
}

/// Which part of the program carries an action out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Changes the document or the selection: [`crate::actions::Editor::run`].
    Edit,
    /// Needs the window (the view, the playhead, a dialog): the app runs it.
    Window,
}

/// One row of the table.
#[derive(Debug, Clone, Copy)]
pub struct Action {
    pub id: ActionId,
    /// The control channel's name for it (`edit.undo`).
    pub name: &'static str,
    /// The menu text when it does not name a step (Undo and Redo add the step's name).
    pub menu: &'static str,
    pub kind: Kind,
}

pub(super) const fn edit(id: ActionId, name: &'static str, menu: &'static str) -> Action {
    Action { id, name, menu, kind: Kind::Edit }
}

pub(super) const fn window(id: ActionId, name: &'static str, menu: &'static str) -> Action {
    Action { id, name, menu, kind: Kind::Window }
}
