use std::sync::OnceLock;

use crate::effects;
use crate::snap::SnapSettings;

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
    /// A registered effect: its index in [`effects::all`].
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
    /// Changes the document or the selection: [`super::Editor::run`].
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

const fn edit(id: ActionId, name: &'static str, menu: &'static str) -> Action {
    Action { id, name, menu, kind: Kind::Edit }
}
const fn window(id: ActionId, name: &'static str, menu: &'static str) -> Action {
    Action { id, name, menu, kind: Kind::Window }
}

/// Every action, in Edit-menu order. Their keys are in `shortcuts::BINDINGS`.
pub const TABLE: &[Action] = &[
    edit(ActionId::Undo, "edit.undo", "Undo"),
    edit(ActionId::Redo, "edit.redo", "Redo"),
    // Repeat the last repeatable command on the current selection: without its dialog (F3,
    // Shift+R), or with its dialog when it has one (F2, Ctrl+R), as in Audition.
    edit(ActionId::RepeatLast, "edit.repeatLast", "Repeat Last Command"),
    window(ActionId::RepeatLastDialog, "edit.repeatLastDialog", "Repeat Last Command…"),
    edit(ActionId::Cut, "edit.cut", "Cut"),
    edit(ActionId::Copy, "edit.copy", "Copy"),
    edit(ActionId::Paste, "edit.paste", "Paste"),
    // New documents and the all-documents commands: the window carries them out (they add or
    // close documents, ask questions, or start saves).
    window(ActionId::CopyToNew, "edit.copy_to_new", "Copy to New"),
    window(ActionId::PasteToNew, "edit.paste_to_new", "Paste to New"),
    window(ActionId::CloseAll, "file.close_all", "Close All"),
    window(ActionId::SaveAll, "file.save_all", "Save All"),
    edit(ActionId::Clipboard1, "edit.clipboard.1", "Set Current Clipboard: 1"),
    edit(ActionId::Clipboard2, "edit.clipboard.2", "Set Current Clipboard: 2"),
    edit(ActionId::Clipboard3, "edit.clipboard.3", "Set Current Clipboard: 3"),
    edit(ActionId::Clipboard4, "edit.clipboard.4", "Set Current Clipboard: 4"),
    edit(ActionId::Clipboard5, "edit.clipboard.5", "Set Current Clipboard: 5"),
    edit(ActionId::CaptureNoisePrint, "nr.capture_print", "Capture Noise Print"),
    edit(ActionId::Delete, "edit.delete", "Delete"),
    edit(ActionId::Silence, "edit.silence", "Silence"),
    // Insert › Silence… asks for a length (the window's dialog), then runs `Editor::insert_silence`.
    window(ActionId::InsertSilence, "edit.insertSilence", "Insert Silence…"),
    // Insert > Audio from File… picks a file (the window's dialog), then `Editor::insert_file`.
    window(ActionId::InsertFile, "edit.insertFile", "Insert Audio from File…"),
    edit(ActionId::Crop, "edit.crop", "Crop"),
    edit(ActionId::DeleteSilence, "edit.deleteSilence", "Delete Silence"),
    edit(ActionId::SelectAll, "edit.selectAll", "Select All"),
    edit(ActionId::DeselectAll, "edit.deselectAll", "Deselect All"),
    edit(ActionId::ClearTimeSelection, "edit.clearTimeSelection", "Clear Time Selection"),
    edit(ActionId::ZeroInward, "edit.zeroCrossings.inward", "Zero Crossings: Adjust Selection Inward"),
    edit(ActionId::ZeroOutward, "edit.zeroCrossings.outward", "Zero Crossings: Adjust Selection Outward"),
    edit(ActionId::ZeroLeftToLeft, "edit.zeroCrossings.leftToLeft", "Zero Crossings: Left Side to Left"),
    edit(ActionId::ZeroLeftToRight, "edit.zeroCrossings.leftToRight", "Zero Crossings: Left Side to Right"),
    edit(ActionId::ZeroRightToLeft, "edit.zeroCrossings.rightToLeft", "Zero Crossings: Right Side to Left"),
    edit(ActionId::ZeroRightToRight, "edit.zeroCrossings.rightToRight", "Zero Crossings: Right Side to Right"),
    // Diagnostics › DeClipper: scan the selection (or the whole file) and redraw clipped peaks.
    edit(ActionId::DeClip, "diagnostics.declip", "DeClipper"),
    // Diagnostics › DeClicker / Automatic Click Remover: find clicks and pops and redraw them.
    edit(ActionId::DeClick, "diagnostics.declick", "DeClicker"),
    edit(ActionId::AutoClick, "diagnostics.autoClickRemover", "Automatic Click Remover"),
    // Both open a dialog (the window's), then `convert::convert` / `convert::interpret_rate` (A161).
    window(ActionId::ConvertSampleType, "edit.convertSampleType", "Convert Sample Type…"),
    window(ActionId::InterpretSampleRate, "edit.interpretSampleRate", "Interpret Sample Rate…"),
    window(ActionId::SetIn, "edit.setIn", "Set In Point to Playhead"),
    window(ActionId::SetOut, "edit.setOut", "Set Out Point to Playhead"),
    edit(ActionId::LeftChannel, "edit.leftChannel", "Left Channel Only"),
    edit(ActionId::RightChannel, "edit.rightChannel", "Right Channel Only"),
    edit(ActionId::BothChannels, "edit.bothChannels", "Both Channels"),
    // The Select submenu's own entries (Select All and Deselect All are the rows above).
    window(ActionId::SelectCurrentView, "select.currentView", "Select Current View"),
    edit(ActionId::SelectToStart, "select.toStart", "Select from Cursor to Start of File"),
    edit(ActionId::SelectToEnd, "select.toEnd", "Select from Cursor to End of File"),
    edit(ActionId::CursorToStart, "view.cursorToStart", "Playhead to Start"),
    edit(ActionId::CursorToEnd, "view.cursorToEnd", "Playhead to End"),
    // Markers (A171, A176, A121): Add Marker is M; the playhead jumps with Ctrl+Alt+Left/Right.
    edit(ActionId::MarkerAdd, "marker.add", "Add Marker"),
    edit(ActionId::MarkerPrev, "marker.prev", "Playhead to Previous Marker"),
    edit(ActionId::MarkerNext, "marker.next", "Playhead to Next Marker"),
    // Move Playhead to Previous / Next (C5.2): the window moves the playhead (C5.3); Alt+Left / Alt+Right.
    window(ActionId::PlayheadPrev, "view.playhead.prev", "Move Playhead to Previous"),
    window(ActionId::PlayheadNext, "view.playhead.next", "Move Playhead to Next"),
    // Delete and convert act on the markers the selection (or cursor) touches; no default keys.
    edit(ActionId::MarkerDelete, "marker.delete", "Delete Marker"),
    edit(ActionId::MarkerToRange, "marker.toRange", "Convert Marker to Range"),
    edit(ActionId::MarkerToPoint, "marker.toPoint", "Convert Marker to Point"),
    // f79: batch writes of parts of the file; the window picks the folder and writes them.
    window(ActionId::ExtractChannels, "edit.extract_channels", "Extract Channels to Mono Files…"),
    window(ActionId::ExportRanges, "marker.exportRanges", "Export Audio of Range Markers…"),
    window(ActionId::ZoomIn, "view.zoomIn", "Zoom In"),
    window(ActionId::ZoomOut, "view.zoomOut", "Zoom Out"),
    window(ActionId::ZoomToSelection, "view.zoomToSelection", "Zoom to Selection"),
    window(ActionId::ZoomOutFull, "view.zoomOutFull", "Zoom Out Full"),
    // Toggles (View menu checkboxes): what follows the owner when switching between documents.
    window(ActionId::ViewSyncSelection, "view.sync.selection", "Synchronise Selection Across Files"),
    window(ActionId::ViewSyncZoom, "view.sync.zoom", "Synchronise Zoom and Scroll Across Files"),
    window(ActionId::ViewSyncPlayhead, "view.sync.playhead", "Synchronise Playhead Across Files"),
    // The interface's face (M1.4): the View menu's radios and the toolbar's two-way switch; both
    // call the window's set-face function, and the window carries the action out.
    window(ActionId::ViewFaceStudio, "view.face.studio", "Studio"),
    window(ActionId::ViewFacePodcast, "view.face.podcast", "Podcast"),
    window(ActionId::ZoomAmpIn, "view.zoom.ampIn", "Zoom In Vertically"),
    window(ActionId::ZoomAmpOut, "view.zoom.ampOut", "Zoom Out Vertically"),
    window(ActionId::ZoomAmpReset, "view.zoom.ampReset", "Reset Vertical Zoom"),
    window(ActionId::ZoomInAtIn, "view.zoom.in_at_in", "Zoom In at In Point"),
    window(ActionId::ZoomInAtOut, "view.zoom.in_at_out", "Zoom In at Out Point"),
    window(ActionId::ZoomPreset1, "view.zoom.preset.1", "Zoom to Time: Slot 1"),
    window(ActionId::ZoomPreset2, "view.zoom.preset.2", "Zoom to Time: Slot 2"),
    window(ActionId::ZoomPreset3, "view.zoom.preset.3", "Zoom to Time: Slot 3"),
    window(ActionId::ZoomPreset4, "view.zoom.preset.4", "Zoom to Time: Slot 4"),
    window(ActionId::ZoomPreset5, "view.zoom.preset.5", "Zoom to Time: Slot 5"),
    window(ActionId::SpectralResolutionUp, "view.spectral.resolutionUp", "Spectral Resolution Up"),
    window(ActionId::SpectralResolutionDown, "view.spectral.resolutionDown", "Spectral Resolution Down"),
    window(ActionId::SpectralScaleMoreLog, "view.spectral.scaleMoreLog", "Spectral Display: More Logarithmic"),
    window(ActionId::SpectralScaleMoreLinear, "view.spectral.scaleMoreLinear", "Spectral Display: More Linear"),
    window(ActionId::SpectralScaleFullLog, "view.spectral.scaleFullLog", "Spectral Display: Fully Logarithmic"),
    window(ActionId::SpectralScaleFullLinear, "view.spectral.scaleFullLinear", "Spectral Display: Fully Linear"),
    window(ActionId::ViewSpectralToggle, "view.spectral.toggle", "Spectral Frequency Display"),
    window(ActionId::ChannelsLayered, "view.channels.layered", "Layer Channels"),
    window(ActionId::ChannelsStacked, "view.channels.stacked", "Stack Channels"),
    window(ActionId::MeterInputToggle, "meter.input.toggle", "Meter Input Signal"),
    window(ActionId::MeterInputArm, "meter.input.arm", "Test Input Levels (Monitor)"),
    window(ActionId::MicCheck, "meter.input.micCheck", "Mic Check..."),
    // The mouse tools (f64): a minimal switch; a fuller tool model is on another branch.
    window(ActionId::ToolSelect, "tool.select", "Time Selection Tool"),
    window(ActionId::ToolHand, "tool.hand", "Hand Tool"),
    window(ActionId::ToolZoom, "tool.zoom", "Zoom Tool"),
    window(ActionId::ToolMarquee, "tool.marquee", "Marquee Selection Tool"),
    window(ActionId::ToolLasso, "tool.lasso", "Lasso Selection Tool"),
    window(ActionId::StatsShow, "stats.show", "Sample Statistics"),
    window(ActionId::StatsGotoPeak, "stats.goto_peak", "Go to Peak"),
    window(ActionId::StatsNextClip, "stats.next_clip", "Next Possibly Clipped Run"),
    window(ActionId::StatsPrevClip, "stats.prev_clip", "Previous Possibly Clipped Run"),
    window(ActionId::EpisodeCheck, "check.run", "Run Episode Check"),
    window(ActionId::CheckNext, "check.next", "Next Finding"),
    window(ActionId::CheckPrev, "check.prev", "Previous Finding"),
    window(ActionId::TranscriptRun, "transcript.run", "Transcribe"),
    window(ActionId::TranscriptFind, "transcript.find", "Find in Transcript"),
    window(ActionId::TranscriptFindNext, "transcript.find_next", "Next Match"),
    window(ActionId::TranscriptFindPrev, "transcript.find_prev", "Previous Match"),
    window(ActionId::TranscriptExportText, "transcript.export_text", "Transcript as Text"),
    window(ActionId::TranscriptExportSrt, "transcript.export_srt", "Transcript as SRT"),
    window(ActionId::TimeDecimal, "view.time_display.decimal", "Decimal (mm:ss.ddd)"),
    window(ActionId::TimeCompact, "view.time_display.compact", "Compact"),
    window(ActionId::TimeSamples, "view.time_display.samples", "Samples"),
    window(ActionId::GotoTime, "view.gotoTime", "Go to Time…"),
    window(ActionId::TimeSmpte24, "view.time_display.smpte_24", "SMPTE 24 fps"),
    window(ActionId::TimeSmpte25, "view.time_display.smpte_25", "SMPTE 25 fps"),
    window(ActionId::TimeSmpte2997Df, "view.time_display.smpte_2997df", "SMPTE 29.97 fps drop"),
    window(ActionId::TimeSmpte2997Ndf, "view.time_display.smpte_2997ndf", "SMPTE 29.97 fps non-drop"),
    window(ActionId::TimeSmpte30, "view.time_display.smpte_30", "SMPTE 30 fps"),
    window(ActionId::TimeSmpte5994, "view.time_display.smpte_5994", "SMPTE 59.94 fps"),
    window(ActionId::TimeCustom, "view.time_display.custom", "Custom frame rate…"),
    window(ActionId::TimeCd75, "view.time_display.cd75", "Compact Disc (mm:ss:ff, 75 fps)"),
    window(ActionId::TimeBarsBeats, "view.time_display.bars_beats", "Bars and Beats"),
    window(ActionId::EditTempo, "view.editTempo", "Edit Tempo…"),
    window(ActionId::SnapFrames, "view.snap_frames.toggle", "Snap to Frames"),
    // The general snapping switches (f09, f49). Plain S is Snapping; the others have no key.
    edit(ActionId::SnapToggle, "view.snap.toggle", "Snapping"),
    edit(ActionId::SnapZeroToggle, "view.snap.zero.toggle", "Snap to Zero Crossings"),
    edit(ActionId::SnapRulerCoarseToggle, "view.snap.ruler_coarse.toggle", "Snap to Ruler (Coarse)"),
    edit(ActionId::SnapRulerFineToggle, "view.snap.ruler_fine.toggle", "Snap to Ruler (Fine)"),
    edit(ActionId::SnapEdgesToggle, "view.snap.edges.toggle", "Snap to Selection Edges and Cursor"),
    edit(ActionId::SnapMarkersToggle, "view.snap.markers.toggle", "Snap to Markers"),
    // Transport (f23, f36). Space (Play / Stop, and resume after Pause) is handled by the window itself.
    window(ActionId::Play, "transport.play", "Play"),
    window(ActionId::Pause, "transport.pause", "Pause"),
    window(ActionId::Stop, "transport.stop", "Stop"),
    window(ActionId::ToggleLoop, "transport.loop", "Loop Playback"),
    window(ActionId::ToggleSkipSelection, "transport.skipSelection", "Skip Selection"),
    window(ActionId::ToggleReturnOnStop, "transport.returnOnStop", "Return to Start Position on Stop"),
    window(ActionId::ToggleAutoScroll, "transport.autoScroll", "Auto-Scroll"),
    window(ActionId::FollowPage, "transport.followPage", "Auto-Scroll Pagewise"),
    window(ActionId::FollowCenter, "transport.followCenter", "Auto-Scroll Centered"),
    window(ActionId::Rewind, "transport.rewind", "Rewind"),
    window(ActionId::FastForward, "transport.fastForward", "Fast Forward"),
    window(ActionId::ToggleRoll, "transport.roll", "Pre/Post-Roll"),
    window(ActionId::ShuttleBack, "transport.shuttle.back", "Shuttle Back"),
    window(ActionId::ShuttleStop, "transport.shuttle.stop", "Shuttle Stop"),
    window(ActionId::ShuttleForward, "transport.shuttle.forward", "Shuttle Forward"),
    window(ActionId::ToggleMatchPanel, "panel.match.toggle", "Match Loudness"),
    window(ActionId::WindowMaximizePanel, "window.maximizePanel", "Maximize Active Frame"),
];

/// The Zoom to Time actions, slot 1 first (f69).
pub const ZOOM_PRESET_ACTIONS: [ActionId; 5] =
    [ActionId::ZoomPreset1, ActionId::ZoomPreset2, ActionId::ZoomPreset3, ActionId::ZoomPreset4, ActionId::ZoomPreset5];

/// The 0-based Zoom to Time slot an action recalls, if it is one of them.
pub fn zoom_preset_slot(id: ActionId) -> Option<usize> {
    ZOOM_PRESET_ACTIONS.iter().position(|a| *a == id)
}

/// The one-shot effects (B002). Kept apart from [`TABLE`] (which holds no `effect.` rows; the
/// registry's effects come through [`all_actions`]) and listed by [`all_actions`] before the registry's.
/// They run synchronously on the caller's thread (the UI thread in the app), so a long
/// selection freezes the window until the effect finishes.
pub const ONE_SHOT: &[Action] = &[
    // One-shot effects on the selection (the whole file with none). Amplify uses the editor's
    // `params` (control verb `PARAM`). Amplify has no row: the registry's Amplify (E2, #28) owns
    // `effect.amplify`, and `ActionId::Amplify` still runs through `Editor::run` with `amplify.db`.
    // Normalize has no row: the registry's Normalize (E3, #29) owns `effect.normalize`, and
    // `ActionId::Normalize` still runs through `Editor::run`.
    edit(ActionId::Reverse, "effect.reverse", "Reverse"),
    edit(ActionId::FadeInLinear, "effect.fadeIn.linear", "Fade In (Linear)"),
    edit(ActionId::FadeInCosine, "effect.fadeIn.cosine", "Fade In (Raised Cosine)"),
    edit(ActionId::FadeOutLinear, "effect.fadeOut.linear", "Fade Out (Linear)"),
    edit(ActionId::FadeOutCosine, "effect.fadeOut.cosine", "Fade Out (Raised Cosine)"),
];

/// One row per registered effect (`effect.<id>`, menu text its name), built once. The names are
/// leaked once so rows can be `'static` like the table's.
fn effect_rows() -> &'static [Action] {
    static ROWS: OnceLock<Vec<Action>> = OnceLock::new();
    ROWS.get_or_init(|| {
        effects::all()
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let name = format!("effect.{}", e.id());
                // Avoid duplicate action names if a one-shot row shares a registered effect id.
                if ONE_SHOT.iter().any(|a| a.name == name) {
                    return None;
                }
                Some(Action { id: ActionId::Effect(i as u16), name: Box::leak(name.into_boxed_str()), menu: e.name(), kind: Kind::Edit })
            })
            .collect()
    })
}

/// The table's rows followed by one row per registered effect: the whole action table.
pub fn all_actions() -> impl Iterator<Item = &'static Action> {
    TABLE.iter().chain(ONE_SHOT).chain(effect_rows())
}

/// The snapping switch `id` flips, if it is one of the snapping actions.
pub fn snap_flag(snap: &mut SnapSettings, id: ActionId) -> Option<&mut bool> {
    match id {
        ActionId::SnapToggle => Some(&mut snap.enabled),
        ActionId::SnapZeroToggle => Some(&mut snap.zero_crossings),
        ActionId::SnapRulerCoarseToggle => Some(&mut snap.ruler_coarse),
        ActionId::SnapRulerFineToggle => Some(&mut snap.ruler_fine),
        ActionId::SnapEdgesToggle => Some(&mut snap.edges),
        ActionId::SnapMarkersToggle => Some(&mut snap.markers),
        _ => None,
    }
}

/// Whether the snapping switch `id` stands for is on (`None` for any other action).
pub fn snap_flag_value(snap: &SnapSettings, id: ActionId) -> Option<bool> {
    snap_flag(&mut { *snap }, id).map(|f| *f)
}

/// Flip a snapping switch; the status-bar message says which and how it is now.
pub fn toggle_snap(snap: &mut SnapSettings, id: ActionId) -> Option<String> {
    let flag = snap_flag(snap, id)?;
    *flag = !*flag;
    let on = *flag;
    let what = match id {
        ActionId::SnapToggle => "Snapping",
        ActionId::SnapZeroToggle => "Snap to zero crossings",
        ActionId::SnapRulerCoarseToggle => "Snap to ruler (coarse)",
        ActionId::SnapRulerFineToggle => "Snap to ruler (fine)",
        ActionId::SnapMarkersToggle => "Snap to markers",
        _ => "Snap to selection edges and cursor",
    };
    Some(format!("{what} {}", if on { "on" } else { "off" }))
}

/// The row every `channel.toggle.<n>` action shares (the channel number is in the id).
const CHANNEL_ROW: Action = edit(ActionId::ToggleChannel(0), "channel.toggle", "Toggle Channel");

/// The table row for `id`.
pub fn action(id: ActionId) -> &'static Action {
    if matches!(id, ActionId::ToggleChannel(_)) {
        return &CHANNEL_ROW;
    }
    all_actions().find(|a| a.id == id).unwrap_or(&TABLE[0])
}

/// The action the control channel calls `name` (table rows only; see [`id_by_name`]).
pub fn by_name(name: &str) -> Option<&'static Action> {
    // The zoom actions also answer to a `view.zoom.*` name (the zoom panel's buttons).
    let name = match name {
        "view.zoom.in" => "view.zoomIn",
        "view.zoom.out" => "view.zoomOut",
        "view.zoom.selection" => "view.zoomToSelection",
        "view.zoom.full" => "view.zoomOutFull",
        n => n,
    };
    // `select.*` also names the two rows that live in the Edit group.
    let name = match name {
        "select.all" => "edit.selectAll",
        "select.none" => "edit.deselectAll",
        n => n,
    };
    all_actions().find(|a| a.name == name)
}

/// The id the control channel's `name` stands for: a table row, or `channel.toggle.<n>`.
pub fn id_by_name(name: &str) -> Option<ActionId> {
    if let Some(n) = name.strip_prefix("channel.toggle.") {
        return n.parse::<u8>().ok().filter(|&n| n < 64).map(ActionId::ToggleChannel);
    }
    by_name(name).map(|a| a.id)
}

/// The clipboard (0 to 4) a Set Current Clipboard action picks.
pub fn clipboard_index(id: ActionId) -> Option<usize> {
    match id {
        ActionId::Clipboard1 => Some(0),
        ActionId::Clipboard2 => Some(1),
        ActionId::Clipboard3 => Some(2),
        ActionId::Clipboard4 => Some(3),
        ActionId::Clipboard5 => Some(4),
        _ => None,
    }
}

/// Whether Repeat Last Command may run `id` again. Delete is not repeatable (Audition), nor are
/// Undo/Redo, the clipboard's Cut and Copy, selection moves and the view.
pub(super) fn repeatable(id: ActionId) -> bool {
    matches!(
        id,
        ActionId::Silence
            | ActionId::Paste
            | ActionId::Crop
            | ActionId::ZeroInward
            | ActionId::ZeroOutward
            | ActionId::ZeroLeftToLeft
            | ActionId::ZeroLeftToRight
            | ActionId::ZeroRightToLeft
            | ActionId::ZeroRightToRight
            | ActionId::Reverse
            | ActionId::Amplify
            | ActionId::Normalize
            | ActionId::FadeInLinear
            | ActionId::FadeInCosine
            | ActionId::FadeOutLinear
            | ActionId::FadeOutCosine
    )
}
