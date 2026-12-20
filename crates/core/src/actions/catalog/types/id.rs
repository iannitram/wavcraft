//! [`ActionId`] enum enumerating all menu, keybinding, and control-channel actions.

/// Declare the [`ActionId`] enum compactly while keeping every variant and payload identical.
macro_rules! action_ids {
    ($($variant:ident $(($ty:ty))?),* $(,)?) => {
        /// An action's id, as the menu, the keys and the control channel name it.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum ActionId {
            $($variant $(($ty))?,)*
        }
    };
}

action_ids! {
    Undo, Redo, Cut, Copy, Paste, Clipboard1, Clipboard2, Clipboard3, Clipboard4, Clipboard5, CopyToNew, PasteToNew, CloseAll,
    SaveAll, Delete, Silence, Crop, DeleteSilence, SelectAll, DeselectAll, ClearTimeSelection, LeftChannel, RightChannel,
    BothChannels, SelectCurrentView, SelectToStart, SelectToEnd, InsertSilence, InsertFile, CursorToStart, CursorToEnd,
    PlayheadPrev, PlayheadNext, SetIn, SetOut, ZoomIn, ZoomOut, ZoomToSelection, ZoomOutFull, ViewSyncSelection, ViewSyncZoom,
    ViewSyncPlayhead, ViewFaceStudio, ViewFacePodcast, ToolSelect, ToolHand, ToolZoom, ToolMarquee, ToolLasso, ZoomAmpIn,
    ZoomAmpOut, ZoomAmpReset, ZoomInAtIn, ZoomInAtOut, ZoomPreset1, ZoomPreset2, ZoomPreset3, ZoomPreset4, ZoomPreset5,
    SpectralResolutionUp, SpectralResolutionDown, SpectralScaleMoreLog, SpectralScaleMoreLinear, SpectralScaleFullLog,
    SpectralScaleFullLinear, ViewSpectralToggle, ChannelsLayered, ChannelsStacked, ZeroInward, ZeroOutward, ZeroLeftToLeft,
    ZeroLeftToRight, ZeroRightToLeft, ZeroRightToRight, RepeatLast, RepeatLastDialog, ConvertSampleType, InterpretSampleRate,
    SnapToggle, SnapZeroToggle, SnapRulerCoarseToggle, SnapRulerFineToggle, SnapEdgesToggle, SnapMarkersToggle,
    ToggleChannel(u8), MeterInputToggle, MeterInputArm, MicCheck, CaptureNoisePrint, DeClip, DeClick, AutoClick, Effect(u16),
    Reverse, Amplify, Normalize, FadeInLinear, FadeInCosine, FadeOutLinear, FadeOutCosine, StatsShow, StatsGotoPeak,
    StatsNextClip, StatsPrevClip, EpisodeCheck, CheckNext, CheckPrev, TranscriptRun, TranscriptFind, TranscriptFindNext,
    TranscriptFindPrev, TranscriptExportText, TranscriptExportSrt, TimeDecimal, TimeCompact, TimeSamples, TimeSmpte24,
    TimeSmpte25, TimeSmpte2997Df, TimeSmpte2997Ndf, TimeSmpte30, TimeSmpte5994, TimeCustom, TimeCd75, TimeBarsBeats,
    EditTempo, SnapFrames, MarkerAdd, MarkerNext, MarkerPrev, MarkerDelete, MarkerToRange, MarkerToPoint, ExtractChannels,
    ExportRanges, GotoTime, Play, Pause, Stop, ToggleLoop, ToggleSkipSelection, ToggleReturnOnStop, ToggleAutoScroll,
    FollowPage, FollowCenter, Rewind, FastForward, ToggleRoll, ShuttleBack, ShuttleStop, ShuttleForward, ToggleMatchPanel,
    WindowMaximizePanel,
}
