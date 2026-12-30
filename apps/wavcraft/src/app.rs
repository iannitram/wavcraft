//! The window: menu, the editor (time ruler, waveform, spectral display) and the status bar.

use crate::check_panel::CheckRun;
use crate::confirm_delete::{Doomed, confirm_delete};
use crate::dialog::{Buttons, Dialog, Press, begin_escape, claim_escape, end_escape, escape, path_label};
use crate::empty_run::empty_run;
use crate::float_size::float_size;
use crate::menu_edges::{Edged, EdgedUi};
use crate::meta_labels;
use crate::theme;
use crate::transcript_panel::{Finder, FinderAction};
use crate::transcript_run::TranscriptRun;
use std::collections::{HashMap, VecDeque};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

use crate::wheel;
use egui::{Color32, Key, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, pos2, vec2};
use wavcraft_core::actions::{self, ActionId, Editor, Kind, Repeat, RepeatDialog, TABLE};
use wavcraft_core::appearance;
use wavcraft_core::bundle;
use wavcraft_core::chanmap::ChannelMap;
use wavcraft_core::convert::{self, ConvertSettings, PresetFile};
use wavcraft_core::dither::{DEFAULT_SEED, DitherSettings, DitherType, Shaping};
use wavcraft_core::doc::append::{self, AppendReport, NewReport};
use wavcraft_core::doc::edit as doc_edit;
use wavcraft_core::doc::newdoc::{self, NewDocOptions};
use wavcraft_core::doc::span::EditSpan;
use wavcraft_core::episode_map::{self, Class};
use wavcraft_core::export::{self, DEFAULT_CHANNEL_PATTERN, DEFAULT_RANGE_PATTERN, ExportOptions};
use wavcraft_core::export_presets::{ExportChoice, ExportPresets};
use wavcraft_core::freq_axis::FreqAxis;
use wavcraft_core::hwprofile::{Hardware, Outcome, ProfileStore};
use wavcraft_core::i18n::{self, tr, tr_args};
use wavcraft_core::input_meter::InputStats;
use wavcraft_core::io::{OpenOptions, RawEncoding, RawSpec};
use wavcraft_core::jobs::{self, JobPoll};
use wavcraft_core::keyboard::Mods;
use wavcraft_core::match_loudness::Target;
use wavcraft_core::meta;
use wavcraft_core::monitors::{self, Monitor};
use wavcraft_core::mp3_options::{MP3_BITRATES, MP3_DEFAULT_BITRATE, Mp3Options};
use wavcraft_core::panels::{self, DockSide, Layout, MetadataDisplay, MetadataField, PanelSet};
use wavcraft_core::probe::{self, FileInfo};
use wavcraft_core::readout::{self, EditorLayout, Readout};
use wavcraft_core::recent::{self, Recent};
use wavcraft_core::resample::Quality;
use wavcraft_core::save::{
    AiffKind, Container, ExtraChunk, FileKind, KeptType, Part, SampleType, SaveError, SaveFormat, SaveOptions, SizeEstimate, VORBIS_DEFAULT_QUALITY,
    estimate_mp3_size, estimate_size, save_as as save_container, save_format_with, save_mp3, save_vorbis, save_wav_with, write_file,
    write_file_atomic,
};
use wavcraft_core::settings::{self, FolderSource, SessionFolder, Settings};
use wavcraft_core::shortcut_sets::{DEFAULT_SET, SetStore};
use wavcraft_core::shortcuts::{Command, Keymap, Shortcut};
use wavcraft_core::snap::SnapSettings;
use wavcraft_core::spectrogram::Columns;
use wavcraft_core::statusbar::{self, StatusField};
use wavcraft_core::store::default_sessions_root;
use wavcraft_core::transport::{self, Follow, Mode, Scrub as DragTracker, Transport};
use wavcraft_core::view::{self, Band, LassoSelection, SpectralSelection, nav_hit};

mod app_helpers;
mod autosave_status;
mod check_fix;
mod control_dispatch;
mod doc_io;
mod doc_lifecycle;
mod doc_open_helpers;
mod edit_rows;
mod editor_view;
mod help_list;
mod hud_place;
mod menu_bar;
pub(crate) mod menu_scroll;
mod offered;
mod open_guard;
mod panel_choice;
mod panels_host;
mod preferences_ui;
mod quit_guard;
mod record_start;
mod recording_ui;
mod refusal;
mod ruler_labels;
mod session_prompt;
mod spectral;
mod startup;
mod status_bits;
mod step_tools;
mod surface_tests;
mod toolbar_fit;
mod transcript_land;
mod transcript_ui;
mod transport_shuttle;
mod ui_driver;
mod ui_verbs;
mod ux_tests;
mod view_rows;
mod window_actions;
mod workbench;
pub(crate) use self::app_helpers::wheel_input;
use self::app_helpers::*;
mod state_types;
pub(crate) use self::state_types::*;
mod files_ui;
mod preferences_pages;
use self::files_ui::FilesPanelEvents;
mod editor_canvas;
use self::editor_canvas::EditorCtx;
use self::editor_canvas::{panel_body_width, panel_menu_button};
mod frame_ui;
mod top_menu;
use wavcraft_core::workspaces::{self, Snapshot, Workspaces};
use wavcraft_core::{
    AmpScale, AmpZoom, ChannelLayout, Clip, DocState, DocView, Document, FileFormat, GRAB_PX, History, NavPart, OpenError, SampleFormat, Selection,
    SpectrogramParams, TimeFormat, Viewport, channel_color, tempo::Tempo,
};

use crate::batch_panel::BatchPanel;
use crate::cd_ui::CdView;
use crate::control;
use crate::convert_ui::{self, ConvertDialog};
use crate::diagnostics_panel::{self, Ask, DiagPanel};
use crate::display;
use crate::doclist::{DocList, Where};
use crate::effect_dialog::{Answer, EffectDialog};
use crate::faces;
use crate::files;
use crate::freq_panel::{self, FreqPanel};
use crate::input_monitor::InputMonitor;
use crate::markers_panel::{Edge, MarkersUi, commit_typed_extent};
use crate::match_ui::MatchUi;
use crate::menus::{self, Cmd, Entry, Item, Menu};
use crate::meters_ui::{self, MetersUi};
use crate::mixer::MixerModel;
use crate::mixpaste;
use crate::multitrack_ui::{MtRequest, MtTool, MtView, OpenFileEntry};
use crate::player::{Devices, Metronome, OutputChoice, Player};
use crate::playlist_panel::PlaylistUi;
use crate::rack_panel::{RackPanel, Request};
use crate::recording::{DEFAULT_PREROLL_MS, Max, Recording};
use crate::recovery::{self, Choice, Recovery};
use crate::shortcut_editor::{Change, ShortcutDialog};
use crate::spectrum::{Job, Renderer};
use crate::statspanel::{Nav, StatsPanel};
use crate::v1::{self, Feature};
use crate::video::{VideoPanel, Waiters};
use wavcraft_core::doc::rec_edit::{self, RecMode, RecPlan, RecTarget};
use wavcraft_core::multitrack::soundcraft_model::{SourceId, TrackId};

/// How long the free-space figure in the status bar is kept before it is read again.
const FREE_SPACE_TTL: std::time::Duration = std::time::Duration::from_secs(5);

pub struct WaveApp {
    /// The spectral divider moved or the display toggled and is not saved yet (saved once the pointer is up).
    spectral_dirty: bool,
    /// Time from the last document change to the first spectral picture of the new state (B2.5).
    edit_picture: spectral::EditToPicture,
    doc: Option<Document>,
    tool: Tool,
    /// Which context menu the last right-click in the editor's rectangle opened (A351).
    menu_area: Menu,
    /// The spectral selection's band, with the time range it was made on: it is live only while
    /// the selection is still that range (any other change of the selection drops it).
    band: Option<(Band, Selection)>,
    /// The spectral Lasso outline, live only while the selection is still its time extent (C4.7).
    lasso: Option<(LassoSelection, Selection)>,
    /// The Marquee / Lasso tool's feather (Hz, ms): a new or changed spectral selection takes it.
    feather_hz: f32,
    feather_ms: f32,
    /// The Marquee drag in progress.
    marquee: Option<MarqueeDrag>,
    /// The Lasso drag in progress (C4.7).
    lasso_drag: Option<LassoDrag>,
    /// Where the current drag began (set when a drag starts, for the Zoom tool and the ruler).
    drag_origin: Option<Pos2>,
    /// The fade handle being dragged (E1.2); `None` when no fade drag is on.
    fade_drag: Option<wavcraft_core::fade_handles::FadeHandle>,
    /// Where the pointer was (screen y) when the fade drag began.
    fade_origin_y: f32,
    /// Bumped on every open, so cached pictures of the previous file are dropped.
    generation: usize,
    view: Viewport,
    /// Vertical (amplitude) zoom of the waveform.
    amp_zoom: AmpZoom,
    /// The zoom navigator drag in progress: the part grabbed and the frames between the view's
    /// start and the pointer when it was grabbed.
    nav_drag: Option<(NavPart, f64)>,
    /// The class of each column the navigator last painted (the Episode Map), for `EPISODEMAP`.
    map_classes: Vec<Class>,
    /// How many markers the navigator last drew on the map (M2.5), for `EPISODEMAP`.
    map_markers: usize,
    /// Where each point marker's tick landed on the map the navigator last painted, in thousandths
    /// of the strip (M2.5), for `EPISODEMAP`.
    map_ticks: Vec<u64>,
    /// How many Episode Check findings the navigator last drew on the map (M2.7), for `EPISODEMAP`.
    map_pins: usize,
    /// Where each finding's pin landed on the map the navigator last painted, in thousandths of the
    /// strip as `(start, end)` (M2.7), for `EPISODEMAP`.
    map_pin_spans: Vec<(u64, u64)>,
    selection: Selection,
    player: Player,
    /// Play mode and options (loop, skip selection, return on stop, pre/post-roll).
    transport: Transport,
    head_scrub: ScrubState,
    hold: Hold,
    clock: Instant,
    /// The start of the current frame's work (set at the start of `logic`, read at the end of `ui`).
    frame_start: Option<Instant>,
    /// The work time in milliseconds of the last frames, newest last (the FRAMETIMES verb).
    frame_times: VecDeque<f64>,
    params: SpectrogramParams,
    /// Which registered panels are shown (Window menu; kept in the settings file).
    panels: PanelSet,
    /// Where the panels are docked (kept in the settings file).
    layout: Layout,
    /// The panel under the pointer last frame, for the maximise and close keys.
    hover: Option<&'static str>,
    hover_next: Option<&'static str>,
    /// Where the docked tabs and zones were drawn this frame, for dropping a dragged tab.
    tab_rects: Vec<(String, Rect)>,
    zone_rects: Vec<(DockSide, Rect)>,
    /// The layout changed while the pointer was down (a zone being resized): save it on release.
    layout_dirty: bool,
    /// How the last floating window was made: "os" (own operating-system window) or "embedded"
    /// (an egui window inside the main one); reported by `PANELS`.
    float_kind: Option<&'static str>,
    /// A text field has keyboard focus inside a floated panel. Keyboard focus is kept per
    /// viewport, so the root window cannot see it; `floating_windows` records it each frame.
    float_typing: bool,
    /// Non-text widget focus in a float, kept separate so Space can still play.
    float_other_focus: bool,
    /// The monitors, when they are faked (`MONITORS simulate`, `WAVCRAFT_MONITORS`); `None` means
    /// the real ones, which this build cannot list (egui reports only the size of the one
    /// monitor), so floating windows are then neither tagged nor moved.
    monitors: Option<Vec<Monitor>>,
    /// Saved workspaces (layout snapshots) and the one in use.
    workspaces: Workspaces,
    /// The name being typed in Window › Workspace › Save as New Workspace.
    workspace_name: String,
    /// The saved rack or workspace a Delete command is asking about.
    pending_delete: Option<Doomed>,
    /// Window › Frequency Analysis.
    freq: FreqPanel,
    spectrum: Option<SpectrumCache>,
    /// A drag on the frequency ruler, while the button is down.
    freq_drag: Option<spectral::FreqDrag>,
    /// Free space in the session folder's disk, when last read.
    free_space: Option<(Instant, Option<u64>)>,
    /// What the last operation was and how long it took (A327): open, save, or an edit.
    last_op: Option<(String, std::time::Duration)>,
    /// The editor's geometry as last painted, for the pointer readout and `HOVER` (A079).
    editor_layout: Option<EditorLayout>,
    /// Screen rectangles used to place the amplitude HUD on a fresh start.
    editor_screen_rect: Option<Rect>,
    toolbar_rect: Option<Rect>,
    /// What is under the pointer now (A079); `None` when it is not over the editor.
    pointer: Option<Readout>,
    renderer: Renderer,
    opening: Option<Opening>,
    /// A Multitrack mixdown is opening: show it in the Waveform Editor, and (Export Mixdown) open
    /// the Export dialog on it, as Audition's Mixdown Session to New File and Export Mixdown do.
    wave_after_open: bool,
    export_after_open: bool,
    /// Test hook (`HOLD_BUSY`, fake input only): counts as an open or save running until then.
    test_busy_until: Option<Instant>,
    /// Files still to open one after the other (Open with several files chosen, `OPEN_MANY`).
    open_queue: VecDeque<PathBuf>,
    /// The files of the queue that could not be opened, reported when the queue is empty.
    open_failures: Vec<(PathBuf, String)>,
    /// Open Append, while it runs.
    appending: Option<Appending>,
    inserting: Option<Inserting>,
    error: Option<String>,
    /// The status bar's short form of a failed open: (the whole error it stands for, the short one).
    error_short: Option<(String, String)>,
    /// A message that is not an error (the session folder was changed).
    notice: Option<String>,
    /// Where opened files' session stores go, and how that was chosen.
    sessions: SessionFolder,
    settings: Settings,
    /// Shared block cache across all open documents so their total stays within `cache_mb`.
    block_cache: wavcraft_core::store::BlockCache,
    /// The interface's face (M1): studio or podcast, loaded from the settings file and changed by
    /// the `FACE` control verb (which writes the setting).
    face: settings::Face,
    /// The Podcast face's current step (M1.5): the step bar's selected button, moved by the `STEP`
    /// control verb and by a click on the bar. Every session starts at Record.
    step: faces::Step,
    /// The settings file (`None` when the system has no config folder).
    settings_path: Option<PathBuf>,
    fit_on_next_frame: bool,
    /// The window title last sent. Sending one asks for a repaint, so it is only sent on change.
    title: String,
    /// The open file's editing state: its history, the active channels, the clipboard.
    editor: Option<Editor>,
    /// Episode Check worker and its report for the document state it scanned (K1.6).
    check_run: CheckRun,
    /// The findings row check.next / check.prev or CHECK click last selected.
    check_row: Option<usize>,
    /// The Before/After comparison of the last `CHECK fix` (K4.9).
    ab: Option<check_fix::Ab>,
    /// Where the open file came from (kept while an edit leaves the document empty).
    doc_path: PathBuf,
    /// Names the current document (the save in flight belongs to one).
    doc_id: u64,
    /// Counts the files opened in this window; the next `doc_id`.
    doc_serial: u64,
    /// The open document's dropped-step count as the last frame saw it, with the document's id (D5.3).
    drop_seen: Option<(u64, u64)>,
    /// The other open documents; the fields above and below hold the current one.
    docs: DocList<DocSlot>,
    /// The "save changes?" prompt is for closing the current document, not the window.
    closing_doc: bool,
    /// "Include markers and other metadata" for the open document (A262): starts as the setting,
    /// changed from File > Save As or `SAVE <path> meta=0|1`.
    include_meta: bool,
    /// The views' copy of the document, being read back after an edit (newest request only).
    rebuilding: Option<Receiver<Result<Document, OpenError>>>,
    /// Play was pressed while `rebuilding` was still building the edited audio (#377): the play
    /// starts from the edited audio when it arrives, not from the old buffer the player holds.
    play_after_edit: bool,
    /// Requests from the control channel, when `WAVCRAFT_CONTROL_PORT` turned it on.
    control: Option<Receiver<control::Request>>,
    /// The step last opened or saved: the file on disk holds it (no unsaved changes while the
    /// current step is this one; undoing back to it clears the mark, as in Audition).
    saved: Option<Arc<DocState>>,
    saving: Option<Saving>,
    /// Extract Channels / Export Range Markers (f79). Not the batch panel's `batch`.
    batch_write: Option<BatchWrite>,
    /// The background edit in progress, if any (no other edit, undo or save runs meanwhile).
    running: Option<Running>,
    /// File › Sample Type on Save: the type every save writes, or `None` to keep the file's own.
    save_type: Option<SampleType>,
    /// What the open document's file was last saved with, for a save that names no type.
    kept_type: Option<KeptType>,
    /// Ogg Vorbis VBR quality, -1 to 10 (`SAVE ... quality=`; sticky once given).
    vorbis_quality: f32,
    /// How AIFF files are written (the export dialog, an export preset, or `SAVE … aiff=`).
    aiff_kind: AiffKind,
    /// MP3 export bit rate in kbps (`SAVE ... bitrate=`; sticky once given).
    mp3_bitrate: u32,
    /// MP3 export mixes a stereo document down to mono (`SAVE ... channels=1`; sticky once given).
    mp3_mono: bool,
    /// The Save As / Export dialog is up.
    export_open: bool,
    /// The control channel's answer to the next file dialog (`None` inside: the dialog was cancelled).
    scripted_pick: Option<Option<PathBuf>>,
    /// What the export dialog (and `SAVEOPTS`) has chosen.
    export_choice: ExportChoice,
    /// The Save As dither choice (A4.4): used when the saved depth is lower than the file's. Not remembered.
    export_dither: DitherSettings,
    /// The Dithering checkbox, and the type it keeps while unticked (A4.4).
    export_dithering: bool,
    export_dither_type: DitherType,
    /// `export_dither` while `export_go` runs a save (A4.4); `None` for every other save.
    save_dither: Option<DitherSettings>,
    /// The named choices, and the file they are kept in.
    export_presets: ExportPresets,
    export_presets_path: Option<PathBuf>,
    /// The name typed in the dialog's preset box.
    export_preset_name: String,
    /// The estimated size shown, with what it was worked out for.
    size_cache: Option<(SizeKey, Result<SizeEstimate, String>)>,
    /// The format the next Save As dialog starts on (from the export dialog).
    dialog_format: Option<SaveFormat>,
    /// The "save changes before closing?" prompt is up.
    confirm_close: bool,
    /// The "save changes before opening another file?" prompt is up (issue #366); the files wait
    /// in `open_queue` until it is answered.
    open_prompt: bool,
    /// A save started from the open prompt: when it fails or the file dialog is cancelled, the
    /// queued files are dropped (the open does not go ahead without the save).
    open_after_save: bool,
    /// Closing was confirmed (or nothing was unsaved): let the next close request through.
    allow_close: bool,
    /// The "work is still running" question is up; the window's close waits for its answer.
    quit: quit_guard::QuitState,
    /// The editor's width last frame, for zoom keys (which have no pointer to zoom around).
    editor_width: f32,
    /// A new document being made from a clip.
    making: Option<Making>,
    /// File > New > Audio File…, while its dialog is up.
    new_audio: Option<NewAudio>,
    /// File > Close All is going through the documents, asking about unsaved ones.
    close_all: bool,
    save_all: Option<SaveAllRun>,
    hud: HudState,
    /// Window › Mixer: the channel strips (C152). Its own flag, not a panels registry entry.
    show_mixer: bool,
    mixer: MixerModel,
    /// Insert › Silence…: the length being typed, in the time format, while the dialog is up.
    insert_silence: Option<String>,
    /// File › Import › Raw Data…: the settings being typed while the dialog is up.
    raw_import: Option<RawDialog>,
    /// Edit › Mix Paste…: the dialog's fields while it is up.
    mix_paste: Option<mixpaste::Dialog>,
    /// View › Time Display › Custom frame rate…: the rate being typed while the dialog is up (A102).
    custom_fps_dialog: Option<String>,
    /// Clear History asks first: it can't be undone.
    confirm_clear_history: bool,
    /// The saved window rectangle: restored and kept on a connected monitor (f76).
    keeper: display::WindowKeeper,
    /// The Files panel (f45, f63, f95; `files` in the panel registry).
    files: files::View,
    /// The window's egui context, for opening a file from a click that has none at hand.
    ctx: egui::Context,
    /// File › Open Recent (f63), and the file it is kept in (`None` when the system has no config folder).
    recent: Recent,
    recent_path: Option<PathBuf>,
    /// Files added by File › Import (f63), not open: listed after the open documents.
    imports: Vec<Import>,
    /// Header details of the open documents' files, by path (filled when the panel needs them).
    meta: HashMap<PathBuf, Meta>,
    /// Edit › Convert Sample Type… (A161): the dialog while it is up (the conversion itself runs
    /// as a background job, `running`).
    convert_dialog: Option<ConvertDialog>,
    /// Edit › Interpret Sample Rate… (A162): the rate being typed while the dialog is up.
    interpret: Option<String>,
    /// Named conversion settings (built in, and the user's from `convert-presets.txt`).
    convert_presets: PresetFile,
    /// Frames a selection drag snaps to besides the ruler: the edges of the selection that was
    /// there when the gesture began (the cursor is its start).
    snap_targets: Vec<u64>,
    /// Recording a take (File › New Recording…, the Record button, `RECORD` on the control channel).
    rec: Recording,
    /// A take being brought into the document.
    integrating: Option<Integrating>,
    /// Window › Markers: the panel, the picked markers, a handle being dragged.
    markers_ui: MarkersUi,
    /// The Playlist panel's list and its runner (session only).
    playlist_ui: PlaylistUi,
    /// Window › Metadata.
    show_metadata: bool,
    /// The Metadata panel's text boxes (one per `meta::FIELDS`) and the source they were filled
    /// from: refilled whenever the current step's metadata is another one.
    meta_draft: Vec<String>,
    meta_for: Option<Arc<wavcraft_core::SourceFormat>>,
    /// The Metadata panel's filter text, and the display sets (which fields it shows; f98).
    meta_filter: String,
    meta_sets: wavcraft_core::meta_view::DisplaySets,
    meta_set_name: String,
    /// Video › Attach Video File…: the picture of a video file at the playhead (f122).
    video: Option<VideoPanel>,
    show_video: bool,
    /// Control-channel `VIDEO frame` requests waiting for their picture.
    video_waiters: Waiters,
    /// A History row had keyboard focus last frame: Up and Down move through the states then.
    history_focus: bool,
    /// The History row to give keyboard focus next frame (after an arrow key moved the cursor).
    history_refocus: Option<usize>,
    /// The effect parameter dialog (f14), while it is up.
    effect_dialog: Option<EffectDialog>,
    /// Effects › Diagnostics.
    diag: DiagPanel,
    /// A `DIAG scan` is waiting: the control request's reply goes to the scan, not the caller.
    diag_wait: bool,
    /// A Generate dialog's Preview is playing (f21): the player holds the preview, not the file.
    previewing: bool,
    /// The live preview of the open effect dialog (E6.2): the worker feeding the player's monitor.
    effect_preview: Option<crate::effect_preview::EffectPreview>,
    /// The keyboard shortcuts in use (the defaults; the user's key file will override them).
    keymap: Keymap,
    /// Where the user's key file is (f46; `None`: the system has no config folder).
    shortcuts_path: Option<PathBuf>,
    /// The saved shortcut sets (f60, A293), in the config folder.
    shortcut_sets: Option<SetStore>,
    /// Edit › Keyboard Shortcuts…, while it is open.
    shortcut_dialog: Option<ShortcutDialog>,
    /// The Multitrack session and its editor view (f103).
    mtv: MtView,
    /// The CD Layout and its view (f121).
    cdv: CdView,
    /// Window › Levels and the statistics window (f26).
    meters: MetersUi,
    /// The Match Loudness panel (f33; `match` in the panel registry).
    matcher: MatchUi,
    /// The input monitor (f56): open only while `meter_input` is on or a mic check listens.
    input: InputMonitor,
    /// Window › Meter Input Signal: the Levels panel shows the input while nothing plays.
    meter_input: bool,
    mic: Option<MicCheck>,
    mic_dialog: Option<MicDialog>,
    /// Edit › Preferences…: the page showing while the dialog is up.
    prefs: Option<PrefPage>,
    /// The settings as they were when Preferences opened: Cancel puts them back (Audition's OK / Cancel).
    prefs_snapshot: Option<String>,
    /// A Ctrl+right-click opened the editor's menu while right-click extends the selection.
    ctrl_context_menu: bool,
    /// Auto Save: the journal writer, and the offer to recover a crashed run's work.
    recovery: Recovery,
    /// The disk figures the Preferences pages show (Auto Save, Media and Disk Cache), made when
    /// one of them opens and refreshed after a change.
    prefs_usage: Option<wavcraft_core::sessions::Usage>,
    /// "Clean up old sessions" asked for and waiting for a yes.
    prefs_confirm_cleanup: bool,
    /// The look last given to egui: (theme set, green accent, brightness and contrast in
    /// thousandths, large controls); `None` until the first frame.
    applied_look: Option<(theme::ThemeSet, bool, i32, i32, bool)>,
    /// The spectrogram palette in use (name, brightness, contrast, as thousandths).
    applied_palette: Option<(settings::SpecPalette, i32, i32)>,
    /// Whether the dark theme is in force (from the Theme preference, or the system's), and the
    /// brightness: what the editor's own painting uses.
    dark: bool,
    brightness: f32,
    contrast: f32,
    /// The Appearance page's preset name box.
    preset_name: String,
    /// Active tabs in the two-pane workbench layout (two-pane left column + Editor/Mixer center).
    workbench_left_top: WorkbenchLeftTop,
    workbench_left_bottom: WorkbenchLeftBottom,
    workbench_center_tab: WorkbenchCenterTab,
    /// Active internal drag from the Files panel onto a Multitrack track.
    drag_file: Option<FileDrag>,
    /// File path or name highlighted in the Files panel after `Reveal Clips In Files Panel`.
    files_reveal_highlight: Option<String>,
    /// Last screen rect of the Files panel, so OS files dropped over it import into Files.
    workbench_files_rect: Option<Rect>,
    /// The devices the Audio Hardware page lists (read when the dialog opens or on Refresh).
    devices: Devices,
    /// The device list being read (the system can be slow to answer).
    devices_rx: Option<Receiver<Devices>>,
    /// The audio hardware settings kept per device setup (f97), and its file.
    profiles: ProfileStore,
    profiles_path: Option<PathBuf>,
    /// The system's devices being read, to pick the setup's profile (at launch).
    profile_rx: Option<Receiver<Vec<String>>>,
    /// Frames still to look at for a held Shift (Shift at launch resets the preferences).
    shift_frames: u32,
    /// Window › Sample Statistics.
    stats: StatsPanel,
    /// Background transcription worker (L1.11).
    transcript_run: TranscriptRun,
    /// Ask-before-download confirmation for the Whisper speech model (L1.13): `None` until first
    /// prompted, `Some(true)` while the modal dialog is open, `Some(false)` after yes/no.
    transcript_confirm: Option<bool>,
    /// Whether a frame has tracked the word under the playhead yet (L2.3): until then
    /// `TRANSCRIPT state` leaves `current=` out.
    transcript_tracked: bool,
    /// The word under the playhead (L2.3): its index, or `None` in a gap between words.
    transcript_current: Option<usize>,
    /// The width in pixels of the transcript lane as last laid out (L2.6); `TRANSCRIPT lane`
    /// reports it, and before the first drawing it is the waveform lane's default width.
    transcript_lane_width: u32,
    /// The filler and pause finder (L4.5): the ticks and the Shorten Pauses To value, kept by the
    /// window between frames.
    finder: Finder,
    /// The Transcript panel's search (L5.5): the query in the search box, set by `TRANSCRIPT find`
    /// and by typing; its matches are highlighted and Next and Previous walk them.
    transcript_query: String,
    /// The index in the query's matches of the match the cursor is on (L5.5); `None` when no match
    /// is chosen yet, so the first Next goes to the first match and the first Previous to the last.
    transcript_find_row: Option<usize>,
    /// Whether the Transcript panel's search box is open (Ctrl+F opens it).
    transcript_search_open: bool,
    /// Whether the search box takes the keyboard focus on the next frame that draws it (L5.5).
    transcript_search_focus: bool,
    /// View › Time Display (kept in the settings file).
    time_format: TimeFormat,
    /// The open document's tempo and time signature (Bars and Beats).
    tempo: Tempo,
    /// Edit Tempo… dialog: the tempo and the time signature as typed.
    tempo_dialog: Option<(String, String)>,
    /// View › Snap to Frames: with a SMPTE time display, the cursor and selection edges set from
    /// the ruler land on frame boundaries. (PR #95 adds the general snapping switch; once both
    /// are merged this is "snapping is on" there, and `TimeFormat::snap_to_frame` is the call.)
    snap_frames: bool,
    /// The Selection/View box being typed in: its name and its text.
    panel_edit: Option<(&'static str, String)>,
    /// The Effects Rack panel and its settings (f31).
    rack: RackPanel,
    /// A clip's source open in the Waveform editor, waiting for Return to session (f116).
    clip_edit: Option<ClipEdit>,
    /// Which metadata fields file-listing panels show (kept in the settings file).
    metadata: MetadataDisplay,
    /// The Metadata Display dialog is up.
    metadata_dialog: bool,
    /// File › Batch Process…
    batch: BatchPanel,
    /// Copy and Paste's side of the system clipboard.
    os_clipboard: crate::oscb::OsClipboard,
    /// The Time panel's readout being typed in (Go to Time), and a digit-drag in progress.
    goto: Option<String>,
    scrub: Option<Scrub>,
    /// Where saved waveform overviews live (`WAVCRAFT_PEAK_CACHE_DIR`, else the system cache).
    peak_dir: PathBuf,
    /// How the open file's overviews were made (cache hit or computed), for `PEAKCACHE info`.
    peak_report: Option<wavcraft_core::PeakReport>,
    /// Help › About is open (it shows the third-party notices).
    show_about: bool,
    /// Help › Keyboard Shortcuts is open (it shows the action list's chords).
    show_shortcuts: bool,
    /// Restore Preference Defaults asks first.
    confirm_reset_prefs: bool,
}

impl WaveApp {
    /// One Preferences page, laid out as Audition's page of the same name. Each control asks for a
    /// change through `action`; the dialog applies it at once (Cancel puts everything back).
    fn preferences_page(&mut self, ui: &mut egui::Ui, page: PrefPage, action: &mut Option<PrefAction>) {
        let m = theme::metrics();
        let not_yet = |ui: &mut egui::Ui, what: &str| {
            ui.weak(format!("WavCraft has no {what} settings yet."));
        };
        match page {
            PrefPage::General => self.pref_page_general(ui, &m, action),
            PrefPage::Appearance => self.pref_page_appearance(ui, &m, action),
            PrefPage::ChannelMapping => self.pref_page_channel_mapping(ui, action),
            PrefPage::AudioHardware => self.pref_page_audio_hardware(ui, &m, action),
            PrefPage::AutoSave => self.pref_page_autosave(ui, action),
            PrefPage::ControlSurface => {
                not_yet(ui, "control surface");
            }
            PrefPage::Data => self.pref_page_data(ui, action),
            PrefPage::Effects => {
                not_yet(ui, "effect plug-in");
            }
            PrefPage::MediaCache => self.pref_page_media_cache(ui, action),
            PrefPage::Memory => self.pref_page_memory(ui, action),
            PrefPage::MarkersMetadata => self.pref_page_markers_metadata(ui, &m, action),
            PrefPage::Multitrack => {
                not_yet(ui, "Multitrack");
            }
            PrefPage::MultitrackClips => {
                not_yet(ui, "Multitrack clip");
            }
            PrefPage::PlaybackRecording => {
                self.pref_page_playback_top(ui, &m, action);
                pref_group(ui, "Punch and Roll", |ui| {
                    self.pref_page_roll_durations(ui, action);
                    ui.horizontal(|ui| {
                        ui.label("Record offset:");
                        let mut off = self.settings.record_offset_ms;
                        let max = settings::MAX_RECORD_OFFSET_MS;
                        if ui.add(egui::DragValue::new(&mut off).range(-max..=max)).changed() {
                            *action = Some(PrefAction::Set("record_offset_ms", off.to_string()));
                        }
                        ui.label("ms");
                    });
                });
                self.pref_page_recordings_folder(ui, action);
            }
            PrefPage::SpectralDisplays => self.pref_page_spectral(ui, action),
            PrefPage::TimeDisplay => self.pref_page_time_display(ui, action),
            PrefPage::Video => {
                not_yet(ui, "video");
            }
            PrefPage::Loudness => self.pref_page_loudness(ui, action),
        }
    }
    fn finish_opening(&mut self) {
        let Some(Opening { path, result: rx, fresh, started, .. }) = &self.opening else { return };
        // The file waits in the channel while an effect's result still has to land.
        if self.open_blocked().is_some() || self.quit_holds_switch() {
            return;
        }
        let fresh = *fresh;
        let took = started.elapsed();
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            // The worker ended without an answer: say so instead of showing "Opening…" forever.
            Err(TryRecvError::Disconnected) => Err("the decoder stopped unexpectedly".to_string()),
        };
        match result {
            Ok(mut doc) => {
                match wavcraft_core::transcript::load_beside(&doc.path) {
                    Ok(Some(t)) => doc.state = doc.state.with_transcript(Some(Arc::new(t))),
                    Ok(None) => {}
                    Err(e) => log::warn!(target: "wavcraft", "the transcript beside {} was not read: {e}", doc.path.display()),
                }
                self.last_op = Some(("Open".to_string(), took));
                // The document that was open stays open, parked; this one is added at the end.
                let path = path.clone();
                // The clipboards outlive the document they were copied from.
                let clips = self.editor.as_mut().map(|e| (std::mem::take(&mut e.clipboards), e.current_clipboard));
                let old = self.editor.is_some().then(|| self.take_slot());
                self.docs.add(old);
                let r = &doc.peak_report;
                log::info!(target: "wavcraft", "peaks for {}: {} in {:.1} ms", path.display(), r.result, r.ms);
                if let Some(e) = &r.write_error {
                    log::warn!(target: "wavcraft", "the peak cache could not be written: {e}");
                }
                self.peak_report = Some(r.clone());
                self.set_audio(Some(doc.state.clone()));
                self.meters.new_file();
                self.matcher.new_file();
                let cap = History::default_cap(&self.sessions.path);
                self.editor = Some(Editor::new(History::new(doc.state.clone(), cap)));
                if let (Some((clips, current)), Some(e)) = (clips, self.editor.as_mut()) {
                    (e.clipboards, e.current_clipboard) = (clips, current);
                }
                self.apply_crossfades();
                self.apply_snap();
                self.saved = if fresh { None } else { self.editor.as_ref().map(|e| e.history.current().clone()) };
                self.doc_path = doc.path.clone();
                self.kept_type = None;
                self.note_recent(&doc.path);
                self.imports.retain(|i| !same_file(&i.path, &doc.path));
                self.tempo = self.settings.tempo_for(&self.doc_path);
                self.player.set_metronome(self.player.metronome(), self.tempo);
                self.doc_serial += 1;
                self.doc_id = self.doc_serial;
                self.include_meta = starting_include_meta(&self.settings);
                self.stats.forget();
                self.playlist_ui.reset();
                self.rebuilding = None;
                self.doc = Some(doc);
                self.drop_video();
                self.generation += 1;
                self.selection = Selection::default();
                self.freq.reset();
                self.spectrum = None;
                self.edit_picture = Default::default();
                self.fit_on_next_frame = true;
                if std::mem::take(&mut self.wave_after_open) {
                    self.mtv.show = false;
                    self.cdv.show = false;
                }
                if std::mem::take(&mut self.export_after_open) {
                    self.open_export_dialog();
                }
            }
            Err(e) => {
                self.open_failures.push((path.clone(), e));
                (self.wave_after_open, self.export_after_open) = (false, false);
            }
        }
        self.opening = None;
    }

    /// Ctrl+O, File › Open and a file dropped on the window (issue #366): the files open as
    /// [`open_many`](Self::open_many) does, but with unsaved edits in the current document they
    /// wait behind the Save / Don't Save / Cancel prompt, as Close does.
    fn request_open(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if let Some(why) = self.open_blocked_for(&paths) {
            self.error = Some(why);
            return;
        }
        if self.unsaved() {
            self.open_prompt = true;
        }
        self.open_many(paths);
    }

    /// The "save changes before opening?" prompt of [`request_open`](Self::request_open).
    fn open_prompt_dialog(&mut self, ctx: &egui::Context) {
        if !self.open_prompt || self.confirm_close {
            return;
        }
        if self.open_queue.is_empty() {
            self.open_prompt = false;
            return;
        }
        let name = path_name(&self.doc_path);
        let mut choice = None;
        // Its own id: a click that answered the quit prompt, in this same place, must not press its buttons.
        let cancelled = Dialog::new(tr("dialog.unsaved")).id(egui::Id::new("unsaved-open")).cancelable(ctx, |ui| {
            ui.label(tr_args("dialog.unsaved.body", &[&name]));
            choice = Buttons::unsaved().show(ui).map(|p| match p {
                Press::Confirm => "save",
                Press::Other(_) => "discard",
                Press::Cancel => "cancel",
            });
        });
        if cancelled {
            choice = Some("cancel");
        }
        if let Some(answer) = choice
            && let Err(e) = self.answer_open_prompt(answer, ctx)
        {
            self.error = Some(e);
        }
    }

    /// Switch to open document `i` (0 is the first opened).
    fn switch_doc(&mut self, i: usize) -> Result<(), String> {
        if self.saving.is_some() {
            return Err("wait for the save to finish".to_string());
        }
        if self.editor.is_none() || i >= self.docs.len(true) {
            return Err(format!("no document {i}"));
        }
        if i == self.docs.current() {
            return Ok(());
        }
        if let Some(why) = self.switch_blocked() {
            return Err(why);
        }
        // One set of clipboards for all documents: a clip copied here can be pasted there.
        let clips = self.editor.as_mut().map(|e| (std::mem::take(&mut e.clipboards), e.current_clipboard));
        let from = self.doc_view();
        let old = self.take_slot();
        let next = self.docs.switch(i, old).unwrap_or_else(|old| old);
        self.put_slot(next);
        self.carry_view_over(from);
        if let (Some((clips, current)), Some(e)) = (clips, self.editor.as_mut()) {
            (e.clipboards, e.current_clipboard) = (clips, current);
        }
        Ok(())
    }

    /// Close the current document without asking; the next one (or the last) takes its place.
    fn remove_current(&mut self) {
        self.halt_play();
        // The clipboard outlives the document it was copied from.
        let clips = self.editor.as_mut().map(|e| (std::mem::take(&mut e.clipboards), e.current_clipboard));
        if let Some(e) = self.take_slot().editor {
            let dir = e.history.current().store().dir().to_path_buf();
            drop(e);
            self.recovery.close(&dir);
        }
        // Work on another document goes on.
        let parked = self.docs.parked().iter().any(|s| s.doc_id == self.check_run.doc);
        if self.check_run.doc == self.doc_id || !parked {
            self.check_run.forget();
        }
        self.stats.forget();
        self.diag.forget();
        if self.transcript_run.running_on() == Some(self.doc_id) {
            self.transcript_run.cancel();
            self.drop_transcript("transcript.dropped_closed");
        }
        self.matcher.new_file();
        self.renderer.clear();
        if let Some(j) = self.running.take() {
            j.job.cancel();
        }
        if let Some(j) = self.inserting.take() {
            j.cancel.store(true, Ordering::Relaxed);
        }
        if let Some(j) = self.appending.take_if(|a| matches!(a.to, AppendTo::Current { doc_id, .. } if doc_id == self.doc_id)) {
            j.cancel.store(true, Ordering::Relaxed);
        }
        self.integrating.take_if(|i| i.doc_id == self.doc_id);
        match self.docs.close_current() {
            Some(next) => {
                self.put_slot(next);
                if let (Some((clips, current)), Some(e)) = (clips, self.editor.as_mut()) {
                    (e.clipboards, e.current_clipboard) = (clips, current);
                }
            }
            None => {
                self.stop_effect_preview();
                self.set_audio(None);
                // Their scans read a file that is gone.
                self.freq.reset();
                self.meters.new_file();
                self.generation += 1;
                self.spectrum = None;
                self.edit_picture = Default::default();
                self.selection = Selection::default();
            }
        }
    }

    /// Window › Files: the open documents as a table.
    fn files_panel(&mut self, ui: &mut egui::Ui) {
        let (shown, columns, table_height, busy, cur) = self.files_panel_prepare(ui);
        let ctx = ui.ctx().clone();
        let mut ev = files_ui::FilesPanelEvents::default();
        egui::ScrollArea::both().max_height(table_height).show(ui, |ui| {
            egui::Grid::new("files_grid").striped(true).show(ui, |ui| {
                self.files_panel_header(ui, &columns);
                for (r, channel) in &shown {
                    if let Some(ch) = *channel {
                        self.files_panel_channel_row(ui, r, ch, &columns, cur, &mut ev);
                        continue;
                    }
                    let revealed = self
                        .files_reveal_highlight
                        .as_deref()
                        .is_some_and(|k| (!r.path.is_empty() && r.path.eq_ignore_ascii_case(k)) || r.name.eq_ignore_ascii_case(k));
                    let on = (!r.imported && r.doc == cur) || revealed;
                    if r.imported {
                        ui.label("");
                    } else if ui.small_button(if self.files.is_expanded(r) { "▾" } else { "▸" }).on_hover_text("Show the channels").clicked() {
                        ev.toggle = Some(r.clone());
                    }
                    for &col in &columns {
                        let resp = self.files_panel_cell(ui, r, col, on, &mut ev);
                        if r.imported {
                            resp.context_menu(|ui| {
                                if ui.button(tr("menu.files.open_this")).clicked() {
                                    ev.go = Some(r.doc);
                                    ui.close();
                                }
                                if v1::offered(Feature::Multitrack) && !r.path.is_empty() && ui.button("Insert into Multitrack").clicked() {
                                    ev.insert_mt = Some(PathBuf::from(&r.path));
                                    ui.close();
                                }
                                if ui.button(tr("menu.files.remove")).clicked() {
                                    ev.unlist = Some(r.doc);
                                    ui.close();
                                }
                            });
                            continue;
                        }
                        resp.context_menu(|ui| {
                            ev.go = Some(r.doc);
                            if v1::offered(Feature::Multitrack) && !r.path.is_empty() && ui.button("Insert into Multitrack").clicked() {
                                ev.insert_mt = Some(PathBuf::from(&r.path));
                                ui.close();
                            }
                            if ui.button("Open…").clicked() {
                                ev.open = true;
                                ui.close();
                            }
                            if ui.add_enabled(!busy, egui::Button::new("Close")).clicked() {
                                ev.close = true;
                                ui.close();
                            }
                            if ui.add_enabled(!r.path.is_empty(), egui::Button::new(reveal_label())).clicked() {
                                ev.reveal = true;
                                ui.close();
                            }
                        });
                    }
                    ui.end_row();
                }
            });
            self.files_panel_empty_area(ui, shown.is_empty(), &mut ev);
        });
        self.files_panel_footer(ui, busy, &mut ev);
        self.files_panel_apply(&ctx, ev);
    }

    /// File › Open: one or several files; several open one after the other, each as its own document.
    fn pick_file(&mut self, _ctx: &egui::Context) {
        if let Some(paths) = Self::audio_dialog().pick_files() {
            self.request_open(paths);
        }
    }

    /// Start the next queued file when none is opening; report the failures when none is left.
    /// Waits while the open prompt is up or a save is running (the file opens after it).
    pub(in crate::app) fn pump_open_queue(&mut self, ctx: &egui::Context) {
        if self.opening.is_some() || self.open_prompt || self.saving.is_some() || self.quit_prompt_up() || self.open_blocked().is_some() {
            return;
        }
        self.open_after_save = false;
        if let Some(path) = self.open_queue.pop_front() {
            self.open(path, ctx);
        } else if !self.open_failures.is_empty() {
            let failed = std::mem::take(&mut self.open_failures);
            let full: Vec<String> = failed.iter().map(|(path, e)| format!("{}: {e}", path.display())).collect();
            log::warn!(target: "wavcraft", "could not open: {}", full.join("; "));
            let short: Vec<String> = failed.iter().map(|(path, e)| status_bits::short_failure(path, e)).collect();
            let full = status_bits::failures(&full);
            self.error_short = Some((full.clone(), status_bits::failures(&short)));
            self.error = Some(full);
            self.notice = None;
        }
    }

    /// Poll the active background save and update document state once finished.
    pub(in crate::app) fn finish_saving(&mut self, ctx: &egui::Context) {
        let Some(saving) = &self.saving else { return };
        let result = match saving.result.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(SaveError::Io(std::io::Error::other("the save stopped unexpectedly"))),
        };
        let Some(saving) = self.saving.take() else { return };
        if result.is_ok() {
            self.last_op = Some(("Save".to_string(), saving.started.elapsed()));
        }
        let label = saving.container.map_or_else(|| format_label(saving.format, saving.aiff).to_string(), |c| c.describe().to_string());
        if let Some(what) = saving.copy {
            match result {
                Ok(()) => {
                    self.error = None;
                    self.notice = Some(format!(
                        "Wrote the {what} to {} ({}); the open file is unchanged",
                        saving.path.display(),
                        FileKind::Wav(saving.ty).describe()
                    ));
                }
                Err(e) => self.error = Some(format!("Not written: {e}. {} is unchanged.", saving.path.display())),
            }
            return;
        }
        match result {
            Ok(()) => self.finish_saving_ok(ctx, saving, &label),
            Err(SaveError::Cancelled) => {
                self.error = None;
                self.notice = Some(format!("Save cancelled. {} is unchanged and the file is still unsaved.", saving.path.display()));
                // The save came from the open prompt: the file does not open without it.
                if std::mem::take(&mut self.open_after_save) {
                    self.open_queue.clear();
                }
            }
            Err(e) => {
                self.close_all = false;
                self.closing_doc = false;
                if std::mem::take(&mut self.open_after_save) {
                    self.open_queue.clear();
                }
                self.error = Some(format!("Not saved: {e}. {} is unchanged.", saving.path.display()));
            }
        }
    }

    /// One docked zone: a tab strip (drag a tab to move it, wheel to change tab, right-click for
    /// the menu) over the front tab's body. Nothing is drawn for a zone with no shown panel.
    fn dock_zone(&mut self, ui: &mut egui::Ui, zone: DockSide) {
        let tabs: Vec<&'static str> = self.layout.visible(zone, &self.panels).into_iter().filter_map(|id| panels::by_id(id).map(|p| p.id)).collect();
        let Some(front) = self.layout.active_in(zone, &self.panels).and_then(panels::by_id).map(|p| p.id) else { return };
        let size = self.layout.effective_size(zone, &self.panels, self.window_size(ui.ctx()));
        let max_w = self.layout.max_size(zone, &self.panels, self.window_size(ui.ctx()));
        let size = if zone == DockSide::Right {
            let font = egui::TextStyle::Button.resolve(ui.style());
            let pad = ui.style().spacing.button_padding.x * 2.0;
            let item_space = ui.style().spacing.item_spacing.x;
            let labels_w: f32 = tabs
                .iter()
                .map(|id| {
                    let title = panels::by_id(id).map_or(*id, |p| p.title);
                    ui.painter().layout_no_wrap(title.to_string(), font.clone(), ui.visuals().text_color()).size().x + pad
                })
                .sum();
            let tab_needed = labels_w + item_space * tabs.len().saturating_sub(1) as f32 + 20.0;
            let needed = tab_needed.max(panel_body_width(front));
            size.max(needed).min(max_w)
        } else {
            size
        };
        let panel = match zone {
            DockSide::Left => egui::Panel::left("zone-left").resizable(false).exact_size(size),
            DockSide::Bottom => egui::Panel::bottom("zone-bottom").resizable(false).exact_size(size),
            _ => egui::Panel::right("zone-right").resizable(false).exact_size(size),
        };
        let shown = panel.show(ui, |ui| {
            // Fill the size the zone was given, so a short panel doesn't shrink the zone (A001: the size is part of the layout).
            ui.set_min_height(ui.available_height());
            let mut wheel = 0.0f32;
            let strip = egui::ScrollArea::horizontal().id_salt(("tabs", zone.name())).show(ui, |ui| {
                ui.horizontal(|ui| {
                    for id in &tabs {
                        let title = panels::by_id(id).map_or(*id, |p| p.title);
                        let label = ui.selectable_label(*id == front, title);
                        let r = ui.interact(label.rect, label.id.with("tab"), Sense::click_and_drag());
                        self.tab_rects.push((id.to_string(), label.rect));
                        if r.clicked() {
                            self.layout.activate(id);
                            self.layout_dirty = true;
                        }
                        if r.drag_started() {
                            egui::DragAndDrop::set_payload(ui.ctx(), id.to_string());
                        }
                        r.context_menu(|ui| self.panel_menu(ui, id));
                    }
                });
            });
            if ui.rect_contains_pointer(strip.inner_rect) {
                wheel =
                    ui.input(|i| i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.x + delta.y } else { 0.0 }).sum());
            }
            if wheel != 0.0 {
                self.layout.cycle(zone, &self.panels, if wheel < 0.0 { 1 } else { -1 });
                self.layout_dirty = true;
            }
            ui.separator();
            self.panel_body(front, ui);
        });
        let rect = shown.response.rect;
        self.zone_rects.push((zone, rect));
        if shown.response.contains_pointer() {
            self.hover_next = Some(front);
        }
    }

    /// A playhead dragged along the ruler (f36) pulled to the nearest snap target under the current
    /// snap settings: markers, ruler ticks, zero crossings and the selection's edges. `frame` is
    /// returned unchanged when snapping is off.
    fn snap_playhead_drag(&self, frame: usize, frames_per_px: f64) -> usize {
        let targets = [self.selection.start() as u64, self.selection.end() as u64];
        self.editor.as_ref().map_or(frame, |e| self.snap_at(e, frame as u64, frames_per_px, &targets) as usize)
    }

    /// A frame set from the ruler, snapped to a timecode frame boundary when the display is SMPTE
    /// and snapping to frames is on.
    fn snap_gesture(&self, frame: usize) -> usize {
        match &self.doc {
            Some(d) if self.snap_frames => self.time_format.snap_to_frame(frame, d.sample_rate(), d.frames()),
            _ => frame,
        }
    }

    /// Keep `tempo` for the open document (View › Edit Tempo…, `PREF set tempo`), in the settings.
    fn set_tempo(&mut self, tempo: Tempo) {
        self.tempo = tempo;
        self.player.set_metronome(self.player.metronome(), tempo);
        if !self.doc_path.as_os_str().is_empty() {
            self.keep_tempo(&self.doc_path.clone(), tempo);
        }
    }

    /// Play from the cursor, or the selection, as the Loop and Skip Selection options say.
    fn start_play(&mut self) {
        self.ab_leave_before_for_new_play();
        if self.rebuilding.is_some() {
            // The edited audio is not on the player yet, and the old buffer is the wrong one to play
            // (#377): the play starts when `finish_rebuild` hands the edited audio over.
            self.play_after_edit = true;
            return;
        }
        let Some(doc) = &self.doc else { return };
        let width = self.editor_width.max(1.0);
        let rate = doc.sample_rate();
        let req = transport::Request {
            selection: self.selection.start()..self.selection.end(),
            cursor: self.selection.start(),
            frames: doc.frames(),
            view: self.view.start..self.view.end(width),
            rate,
            looping: self.transport.looping,
            skip_selection: self.transport.skip_selection,
            preroll: self.roll_frames(self.settings.preroll().as_secs_f64(), rate),
            postroll: self.roll_frames(self.settings.postroll().as_secs_f64(), rate),
        };
        let Some((plan, from)) = transport::plan_for(&req) else {
            self.notice = Some("Nothing to play from here".to_string());
            return;
        };
        self.head_scrub.pos = None;
        self.transport.auto_scroll = true;
        if self.player.start(&plan, from) {
            self.transport.mode = Mode::Playing;
            self.transport.play_start = self.selection.start();
        }
    }

    /// Window › History: every step, the current one highlighted; click one to go to it.
    fn history_panel(&mut self, ui: &mut egui::Ui) {
        // The panel's background menu: Undo and Redo (each row keeps its own Delete State menu).
        let background = ui.interact(ui.max_rect(), ui.id().with("history-menu"), Sense::click());
        let entries = Menu::History.entries();
        let mut chosen = None;
        background.context_menu(|ui| chosen = self.menu_rows(ui, &entries));
        if let Some(item) = chosen
            && let Err(e) = self.run_item(item, ui.ctx(), false)
        {
            self.notice = Some(e);
        }
        // The panel's ≡ menu: a row above its body (the tab strip names the panel).
        let maximized = self.layout.maximized(&self.panels) == Some("history");
        let mut chosen = None;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| chosen = panel_menu_button(ui, maximized, "history"));
        });
        if let Some(item) = chosen
            && let Err(e) = self.run_panel_item("history", item)
        {
            self.notice = Some(e);
        }
        let Some(editor) = self.editor.as_ref() else {
            ui.label(tr("history.no_file"));
            return;
        };
        let (cursor, dropped) = (editor.history.cursor(), editor.history.dropped_total());
        let labels: Vec<String> = editor.history.steps().iter().map(|s| s.label().to_string()).collect();
        let (held, dir) = (editor.history.held_bytes(), editor.history.current().store().dir().to_path_buf());
        if dropped > 0 {
            ui.label(tr_args("history.dropped", &[&dropped.to_string(), &format!("{:.1}", editor.history.cap_disk_bytes() as f64 / 1e9)]));
        }
        let mut go = None;
        let mut delete = None;
        let mut focus = false;
        let refocus = self.history_refocus.take();
        egui::ScrollArea::vertical().max_height(ui.available_height() - 60.0).show(ui, |ui| {
            for (i, label) in labels.iter().enumerate() {
                let r = ui.selectable_label(i == cursor, label);
                if refocus == Some(i) {
                    r.request_focus();
                    r.scroll_to_me(None);
                }
                focus |= r.has_focus();
                if r.clicked() && i != cursor {
                    go = Some(i);
                }
                r.context_menu(|ui| {
                    if ui.add_enabled(i > 0, egui::Button::new("Delete State")).on_hover_text("Removes this state and every later one").clicked() {
                        delete = Some(i);
                        ui.close();
                    }
                });
            }
        });
        self.history_focus = focus || refocus.is_some();
        ui.separator();
        let free = wavcraft_core::space::free_space(&dir).map_or_else(|| tr("history.unknown"), |b| format!("{:.1} GB", b as f64 / 1e9));
        ui.label(tr_args("history.session", &[&format!("{:.1}", held as f64 / 1e6), &free]));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(cursor > 0, egui::Button::new("Delete State"))
                .on_hover_text("Removes the highlighted state and every later one")
                .clicked()
            {
                delete = Some(cursor);
            }
            if ui.add_enabled(labels.len() > 1, egui::Button::new(tr("history.clear"))).clicked() {
                self.confirm_clear_history = true;
            }
        });
        if self.saving.is_none() && self.running.is_none() {
            if let Some(i) = delete {
                self.history_delete(i, ui.ctx());
            } else if let Some(i) = go {
                self.history_go(i, ui.ctx());
            }
        }
    }

    fn finish_rebuild(&mut self) {
        let Some(rx) = &self.rebuilding else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(OpenError::Io("the worker stopped unexpectedly".to_string())),
        };
        self.rebuilding = None;
        let play_now = std::mem::take(&mut self.play_after_edit);
        match result {
            Ok(doc) => {
                // Edit while playing (f48): the player takes the edited audio and the play goes on
                // from the same place in the music, moved across the edit. A Generate preview holds
                // the player with its own audio, so it keeps the plain hand-over.
                match self.doc.as_ref().filter(|_| !self.previewing) {
                    Some(old) => self.player.replace_audio(Some(doc.state.clone()), &EditSpan::between(&old.state, &doc.state)),
                    None => self.set_audio(Some(doc.state.clone())),
                }
                self.doc = Some(doc);
                self.generation += 1;
                self.edit_picture.document_ready(self.generation);
                // A Play pressed during the rebuild (#377) starts now, on the edited audio.
                if play_now && self.transport.mode == Mode::Stopped && !self.player.is_playing() {
                    self.start_play();
                }
                // Keep the last picture while the spectral worker refreshes stale visible blocks.
            }
            Err(OpenError::Empty) => {
                self.set_audio(None);
                self.doc = None;
                self.notice = Some("The file is empty now (Edit › Undo brings the audio back)".to_string());
            }
            Err(e) => {
                log::warn!(target: "wavcraft", "could not show the edited document: {e}");
                self.error = Some(format!("Could not show the edited document: {e}"));
            }
        }
    }

    /// Answer one control-channel line (see `control.rs`).
    fn control_request(&mut self, line: &str, ctx: &egui::Context) -> String {
        let (cmd, rest) = line.split_once(' ').unwrap_or((line, ""));
        match cmd {
            // Scrub: the playhead is dragged to <frame>; `SCRUB end` lets go.
            "SCRUB" => {
                if rest.trim() == "end" {
                    self.scrub_end();
                    return "OK".to_string();
                }
                match rest.trim().parse::<usize>() {
                    Ok(frame) if self.doc.is_some() => {
                        self.head_scrub.dragging = true;
                        self.scrub_to(frame);
                        format!("OK pos={} speed={}", self.head_scrub.pos.unwrap_or(0), self.head_scrub.speed)
                    }
                    _ => "ERR SCRUB <frame> (with a file open) or SCRUB end".to_string(),
                }
            }
            // OPEN_PICK <p1> [...]: what Ctrl+O and a drop do (issue #366): with unsaved edits the
            // open waits behind the prompt, answered by OPEN_ANSWER. Paths split as OPEN_MANY's.
            "OPEN_PICK" if !rest.trim().is_empty() => {
                let paths = split_paths(rest);
                let n = paths.len();
                if let Some(why) = self.open_blocked_for(&paths) {
                    return format!("ERR {why}");
                }
                self.request_open(paths);
                format!("OK queued={n} prompt={}", u8::from(self.open_prompt))
            }
            // OPEN_ANSWER save|discard|cancel: answers the open prompt (see request_open).
            "OPEN_ANSWER" => match self.answer_open_prompt(rest.trim(), ctx) {
                Ok(()) => format!("OK prompt={}", u8::from(self.open_prompt)),
                Err(e) => format!("ERR {e}"),
            },
            _ => self.control_dispatch_all(cmd, rest, line, ctx),
        }
    }
    fn menu(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            crate::menu_keys::start_bar(ui.ctx());
            crate::menu_keys::bar_menu(ui, menus::bar::FILE.label(), |ui| {
                let (has_doc, busy) = self.top_menu_file_core(ui);
                self.top_menu_file_tail(ui, has_doc, busy);
            });
            crate::menu_keys::bar_menu(ui, menus::bar::EDIT.label(), |ui| self.edit_menu(ui));
            self.top_menu_multitrack(ui);
            self.top_menu_clip(ui);
            crate::menu_keys::bar_menu(ui, menus::bar::EFFECTS.label(), |ui| self.effects_menu(ui));
            crate::menu_keys::bar_menu(ui, menus::bar::FAVORITES.label(), |ui| self.favorites_menu(ui));
            crate::menu_keys::bar_menu(ui, menus::bar::VIEW.label(), |ui| {
                self.top_menu_view_face(ui);
                let choice = offered::editor_choice(v1::RELEASE);
                let switched = choice && ui.menu_radio_value(&mut self.mtv.show, false, menus::bar::WAVEFORM_EDITOR.label()).clicked();
                self.top_menu_view_mid(ui, switched);
                self.top_menu_view_lower(ui);
            });
            crate::menu_keys::bar_menu(ui, menus::bar::WINDOW.label(), |ui| {
                self.top_menu_window_upper(ui);
                if menus::bar::MIXER_PANEL.offered_in(v1::RELEASE) {
                    ui.menu_checkbox(&mut self.show_mixer, menus::bar::MIXER_PANEL.label());
                }
                self.top_menu_window_lower(ui);
            });
            self.top_menu_video(ui);
            self.top_menu_help(ui);
            self.top_menu_transport(ui);
        });
    }

    /// Free space in the session folder's disk, read again at most every few seconds.
    fn free_space_now(&mut self) -> Option<u64> {
        if let Some((at, bytes)) = self.free_space
            && at.elapsed() < FREE_SPACE_TTL
        {
            return bytes;
        }
        let bytes = wavcraft_core::space::free_space(&self.sessions.path);
        self.free_space = Some((Instant::now(), bytes));
        bytes
    }

    fn status(&mut self, ui: &mut egui::Ui) {
        let (mut cancel_job, mut cancel_open, mut changed) = (false, false, false);
        let top = ui.available_rect_before_wrap();
        let bar = Rect::from_min_size(top.min, vec2(top.width(), ui.spacing().interact_size.y + theme::metrics().space_xs));
        let menu = ui.interact(bar, ui.id().with("status-menu"), Sense::click());
        menu.context_menu(|ui| {
            ui.label(tr("menu.status_heading"));
            for field in StatusField::ALL {
                let mut shown = self.settings.status_fields.is_shown(field);
                if ui.menu_checkbox(&mut shown, field.label()).changed() {
                    self.settings.status_fields.set(field, shown);
                    changed = true;
                }
            }
        });
        if changed {
            self.persist_settings();
        }
        let (mut convert, fields) = (false, self.settings.status_fields);
        let free = if self.doc.is_some() && fields.is_shown(StatusField::FreeSpace) { Some(self.free_space_now()) } else { None };
        ui.horizontal(|ui| {
            let behind = self.transcript_run.running() || self.check_run.running() || self.appending.is_some();
            if (self.running.is_some() || behind || self.rec.status_text().is_some())
                && let Some(e) = &self.error
            {
                ui.colored_label(theme::pal().cursor, e);
            }
            if let Some((text, warn)) = self.rec.status_text() {
                ui.colored_label(if warn { theme::pal().cursor } else { theme::pal().text }, text);
            } else if let Some(o) = &self.opening {
                ui.spinner();
                let permille = o.progress.load(Ordering::Relaxed);
                ui.label(tr_args("status.opening", &[&o.path.display().to_string(), &(permille / 10).to_string()]));
                status_bits::job_progress(ui, u64::from(permille));
                if ui.button("Cancel").on_hover_text("Stop opening: no document is added").clicked() {
                    cancel_open = true;
                }
            } else if let Some(r) = &self.running {
                ui.spinner();
                ui.label(format!("{}… {}%", r.job.label(), r.job.permille() / 10));
                status_bits::job_progress(ui, u64::from(r.job.permille()));
                if ui.button("Cancel").clicked() {
                    cancel_job = true;
                }
            } else {
                self.frame_status_rest(ui, free, fields, &mut convert);
            }
        });
        if convert {
            let ctx = ui.ctx().clone();
            let _ = self.run_action(ActionId::ConvertSampleType, &ctx);
        }
        if cancel_job && let Some(r) = &self.running {
            r.job.cancel();
        }
        if cancel_open {
            self.cancel_opening();
        }
    }

    /// The Zoom panel's buttons and Zoom to Time slots.
    fn zoom_panel(&mut self, ui: &mut egui::Ui) {
        let open = self.doc.is_some();
        ui.horizontal_wrapped(|ui| {
            let buttons = [
                (ActionId::ZoomIn, "Zoom in on time (=)"),
                (ActionId::ZoomOut, "Zoom out on time (-)"),
                (ActionId::ZoomToSelection, "Zoom to the selection (Shift+S)"),
                (ActionId::ZoomInAtIn, "Zoom in, keeping the selection start where it is"),
                (ActionId::ZoomInAtOut, "Zoom in, keeping the selection end where it is"),
                (ActionId::ZoomOutFull, "Zoom out to the whole file"),
                (ActionId::ZoomAmpIn, "Zoom in vertically (Alt+=, Alt+wheel)"),
                (ActionId::ZoomAmpOut, "Zoom out vertically (Alt+-, Alt+wheel)"),
            ];
            for (id, tip) in buttons {
                let usable = open && (id != ActionId::ZoomToSelection || !self.selection.is_empty());
                // The View menu's names.
                if ui.add_enabled(usable, egui::Button::new(actions::action(id).menu)).on_hover_text(tip).clicked() {
                    let _ = self.run_action(id, ui.ctx());
                }
            }
        });
        // Zoom to Time slots (click: recall; right-click: store the current view).
        ui.horizontal_wrapped(|ui| {
            ui.label("Zoom to Time:");
            for (slot, id) in actions::ZOOM_PRESET_ACTIONS.into_iter().enumerate() {
                let secs = self.settings.zoom_presets.0[slot];
                let tip = format!("Show {} across the window. Right-click: store the current view in this slot.", slot_text(secs));
                let resp = ui.add_enabled(open, egui::Button::new(slot_text(secs))).on_hover_text(tip);
                if resp.clicked() {
                    let _ = self.run_action(id, ui.ctx());
                }
                resp.context_menu(|ui| {
                    if ui.button(tr("menu.zoom_slot_from_view")).clicked() {
                        let _ = self.set_zoom_slot(slot);
                        ui.close();
                    }
                });
            }
        });
    }

    /// Draw the Waveform/Spectral editor canvas and handle pointer/keyboard gestures.
    fn editor(&mut self, ui: &mut egui::Ui) {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let full = response.rect;
        self.editor_screen_rect = Some(full);
        let c = &self.settings.colors;
        let ground = c.background.map_or(theme::pal().background, |[r, g, b]| theme::rgb(r, g, b));
        painter.rect_filled(full, 0.0, contrast(brighten(ground, self.brightness), self.contrast));
        let Some((frames, rate, channels)) = self.doc.as_ref().map(|d| (d.frames(), d.sample_rate(), d.channels().max(1))) else {
            self.editor_empty_state(ui, &painter, full);
            return;
        };
        let ec = self.editor_build_ctx(full, frames, rate, channels);
        self.editor_handle_wheel(ui, &response, &ec);
        let (freq_busy, freq_ruler_dragged) = self.editor_freq_ruler_drag(ui, &response, &ec);
        let fade_preview = self.editor_fade_handles(ui, &response, &ec);
        let shift = ui.input(|i| i.modifiers.shift);
        let select = self.tool.selects_time() && fade_preview.is_none() && !freq_busy;
        let (time_fmt, snap_frames) = (self.time_format, self.snap_frames);
        let frame_at = |view: &Viewport, pos: Pos2| ec.frame_at(view, pos, time_fmt, snap_frames);
        let marquee_hit = if self.tool == Tool::Marquee { ec.spectrum_zone } else { None };
        let marquee_starts = marquee_hit.is_some_and(|a| {
            response.drag_started_by(egui::PointerButton::Primary) && ui.input(|i| i.pointer.press_origin()).is_some_and(|o| a.contains(o))
        });
        let lasso_hit = if self.tool == Tool::Lasso { ec.spectrum_zone } else { None };
        let lasso_starts = lasso_hit.is_some_and(|a| {
            response.drag_started_by(egui::PointerButton::Primary) && ui.input(|i| i.pointer.press_origin()).is_some_and(|o| a.contains(o))
        });
        if !freq_ruler_dragged {
            self.editor_marker_drag(ui, &response, &ec);
            if select
                && self.markers_ui.drag.is_none()
                && response.drag_started_by(egui::PointerButton::Primary)
                && ui.input(|i| i.pointer.press_origin()).is_some_and(|o| ec.ruler_rect.contains(o))
            {
                self.head_scrub.dragging = true;
            }
            if self.head_scrub.dragging {
                if response.dragged()
                    && let Some(pos) = response.interact_pointer_pos()
                {
                    self.head_scrub.pending = Some(self.snap_playhead_drag(frame_at(&self.view, pos), self.view.frames_per_px));
                }
                if response.drag_stopped() {
                    self.head_scrub.ended = true;
                }
            } else if select && self.markers_ui.drag.is_none() {
                self.editor_select_gesture(ui, &response, &ec, shift);
            }
            self.editor_pan_zoom_gestures(ui, &response, &ec, freq_busy);
            self.editor_marquee_lasso_escape(ui, &response, &ec, marquee_hit, marquee_starts, lasso_hit, lasso_starts);
        }
        if (self.settings.right_click_menu || self.ctrl_context_menu) && self.doc.is_some() {
            if response.secondary_clicked() {
                let in_ruler = response.interact_pointer_pos().is_some_and(|p| ec.ruler_rect.contains(p));
                self.menu_area = if in_ruler { Menu::Ruler } else { Menu::Editor };
            }
            let entries = self.menu_area.entries();
            let mut chosen = None;
            response.context_menu(|ui| chosen = self.menu_rows(ui, &entries));
            if let Some(item) = chosen
                && let Err(e) = self.run_item(item, ui.ctx(), false)
            {
                self.notice = Some(e);
            }
        }
        let ppp = ui.ctx().pixels_per_point();
        let hair = 1.0 / ppp.max(1.0);
        let (start, end) = (self.view.start, self.view.end(ec.width));
        let (_divider, wave_area, spectrum_area) = self.editor_ruler_and_divider(ui, &painter, &response, &ec);
        let (mut toggled, mut transcript_click) = (None, None);
        if let Some(area) = wave_area {
            (toggled, transcript_click) = self.editor_draw_waveform(ui, &painter, &ec, area, start, end, ppp, hair, fade_preview.as_ref());
        }
        let ruler_resp = ui.interact(ec.amp_ruler, ui.id().with("amp-ruler"), Sense::click());
        let mut chosen_scale = None;
        let current_scale = self.settings.amp_scale;
        ruler_resp.context_menu(|ui| {
            for s in AmpScale::ALL {
                if ui.menu_radio(current_scale == s, s.menu()).clicked() {
                    chosen_scale = Some(s);
                    ui.close();
                }
            }
        });
        if let Some(area) = spectrum_area {
            self.editor_draw_spectrum(ui, &painter, &ec, area, start, end, ppp);
        }
        self.editor_draw_spectral_overlays(&painter, &ec, spectrum_area);
        self.editor_draw_selection_playhead(ui, &painter, &ec, wave_area, spectrum_area);
        self.editor_finish_actions(ui, wave_area, spectrum_area, transcript_click, chosen_scale, toggled);
    }
}

impl eframe::App for WaveApp {
    /// Runs before every frame, and also while the window is hidden, minimised or covered (eframe
    /// skips `ui` then, but still calls this on `request_repaint`): the workers' results and the
    /// control channel must not wait for the window to be shown (the 2026-10-19 by-eye check
    /// found the channel silent behind another window).
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app_frame_logic(ctx, frame);
    }

    fn on_exit(&mut self) {
        self.keeper.save_now();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frame_ui_pre(&ctx);
        self.open_prompt_dialog(&ctx);
        self.frame_ui_keys(&ctx);
        if let Some(path) = self.frame_ui_drag_drop(&ctx) {
            self.request_open(vec![path]);
        }
        if self.settings.layout_style == settings::LayoutStyle::Workbench {
            self.ui_workbench(ui);
        } else {
            let studio = self.frame_ui_studio_chrome(ui, &ctx);
            #[allow(clippy::collapsible_if)]
            if studio {
                if self.show_mixer && v1::offered(Feature::Multitrack) {
                    egui::Panel::bottom("mixer")
                        .resizable(true)
                        .default_size(theme::metrics().mixer_panel_height)
                        .show(ui, |ui| self.mixer.show(ui, self.mtv.mt.as_mut().map(|m| &mut m.session)));
                }
            }
            self.frame_ui_studio_center(ui, &ctx, studio);
        }
        self.frame_ui_dialogs(&ctx);
        self.frame_ui_post(&ctx);
    }
}

impl WaveApp {
    /// Format the About WavCraft version line including the embedded `WAVCRAFT_COMMIT` hash.
    pub(in crate::app) fn about_version_text() -> String {
        format!("Version {} (commit {})", env!("CARGO_PKG_VERSION"), env!("WAVCRAFT_COMMIT"))
    }

    /// Format the `ABOUT` control-channel response with third-party notice size and `WAVCRAFT_COMMIT`.
    pub(in crate::app) fn about_control_reply() -> String {
        format!("OK notices_bytes={} commit={}", crate::notices::TEXT.len(), env!("WAVCRAFT_COMMIT"))
    }
}

impl WaveApp {
    /// Format the About WavCraft version line including the embedded `WAVCRAFT_COMMIT` hash.
    pub(in crate::app) fn about_version_text() -> String {
        format!("Version {} (commit {})", env!("CARGO_PKG_VERSION"), env!("WAVCRAFT_COMMIT"))
    }

    /// Format the `ABOUT` control-channel response with third-party notice size and `WAVCRAFT_COMMIT`.
    pub(in crate::app) fn about_control_reply() -> String {
        format!("OK notices_bytes={} commit={}", crate::notices::TEXT.len(), env!("WAVCRAFT_COMMIT"))
    }
}

#[cfg(test)]
mod core_tests;

#[cfg(test)]
#[path = "issue1219_tests.rs"]
mod issue1219_tests;
#[cfg(test)]
#[path = "panels_audit_tests.rs"]
mod panels_audit_tests;

#[cfg(test)]
#[path = "b2_3_freq_scale_tests.rs"]
mod b2_3_freq_scale_tests;

#[cfg(test)]
#[path = "g3_alt5_tests.rs"]
mod g3_alt5_tests;

#[cfg(test)]
#[path = "c5_6_space_button_tests.rs"]
mod c5_6_space_button_tests;

#[cfg(test)]
#[path = "h2_7_double_click_tests.rs"]
mod h2_7_double_click_tests;

#[cfg(test)]
#[path = "b2_1_spectral_toggle_tests.rs"]
mod b2_1_spectral_toggle_tests;

#[cfg(test)]
#[path = "h3_marker_jump_tests.rs"]
mod h3_marker_jump_tests;

#[cfg(test)]
#[path = "h1_star_marker_tests.rs"]
mod h1_star_marker_tests;

#[cfg(test)]
#[path = "h1_3_marker_selection_tests.rs"]
mod h1_3_marker_selection_tests;

#[cfg(test)]
#[path = "i3_shortcut_help_tests.rs"]
mod i3_shortcut_help_tests;

#[cfg(test)]
#[path = "i3_help_window_tests.rs"]
mod i3_help_window_tests;

#[cfg(test)]
#[path = "j4_meter_tests.rs"]
mod j4_meter_tests;

#[cfg(test)]
#[path = "m2_map_tests.rs"]
mod m2_map_tests;

#[cfg(test)]
#[path = "m1_face_tests.rs"]
mod m1_face_tests;

#[cfg(test)]
#[path = "m1_4_face_switch_tests.rs"]
mod m1_4_face_switch_tests;

#[cfg(test)]
#[path = "m1_6_layout_tests.rs"]
mod m1_6_layout_tests;

#[cfg(test)]
#[path = "n1_parity_tests.rs"]
mod n1_parity_tests;

#[cfg(test)]
#[path = "n3_mcp_window_tests.rs"]
mod n3_mcp_window_tests;

#[cfg(test)]
#[path = "n4_run_script_tests.rs"]
mod n4_run_script_tests;

#[cfg(test)]
#[path = "l1_12_sidecar_tests.rs"]
mod l1_12_sidecar_tests;

#[cfg(test)]
#[path = "h2_8_typed_cell_tests.rs"]
mod h2_8_typed_cell_tests;

#[cfg(test)]
#[path = "e1_2_fade_handle_tests.rs"]
mod e1_2_fade_handle_tests;

#[cfg(test)]
#[path = "l4_4_fillers_tests.rs"]
mod l4_4_fillers_tests;

#[cfg(test)]
#[path = "l4_4_fix_tests.rs"]
mod l4_4_fix_tests;

#[cfg(test)]
#[path = "l1_18_status_tests.rs"]
mod l1_18_status_tests;

#[cfg(test)]
#[path = "l1_19_apply_tests.rs"]
mod l1_19_apply_tests;

#[cfg(test)]
#[path = "l1_19_unknown_shift_tests.rs"]
mod l1_19_unknown_shift_tests;

#[cfg(test)]
#[path = "l2_4_panel_tests.rs"]
mod l2_4_panel_tests;

#[cfg(test)]
#[path = "l2_6_lane_tests.rs"]
mod l2_6_lane_tests;

#[cfg(test)]
#[path = "a3_mp3_tests.rs"]
mod a3_mp3_tests;
#[cfg(test)]
#[path = "b1_frametimes_tests.rs"]
mod b1_frametimes_tests;

#[cfg(test)]
#[path = "b2_5_edit_picture_tests.rs"]
mod b2_5_edit_picture_tests;

#[cfg(test)]
mod reset_tests;

#[cfg(test)]
mod step_name_tests;

#[cfg(test)]
#[path = "issue1000_tests.rs"]
mod issue1000_tests;

#[cfg(test)]
#[path = "issue1002_tests.rs"]
mod issue1002_tests;

#[cfg(test)]
#[path = "issue366_tests.rs"]
mod issue366_tests;

#[cfg(test)]
mod look_tests;

#[cfg(test)]
mod amplitude_hud_layout_tests;

#[cfg(test)]
#[path = "issue369_tests.rs"]
mod issue369_tests;

#[cfg(test)]
#[path = "issue377_tests.rs"]
mod issue377_tests;

#[cfg(test)]
#[path = "f3_2_effect_preset_tests.rs"]
mod f3_2_effect_preset_tests;

#[cfg(test)]
#[path = "a2_title_star_tests.rs"]
mod a2_title_star_tests;

#[cfg(test)]
#[path = "a1_open_cancel_tests.rs"]
mod a1_open_cancel_tests;

#[cfg(test)]
#[path = "j1_recordings_row_tests.rs"]
mod j1_recordings_row_tests;

#[cfg(test)]
#[path = "a2_close_prompt_tests.rs"]
mod a2_close_prompt_tests;

#[cfg(test)]
#[path = "c5_space_return_tests.rs"]
mod c5_space_return_tests;

#[cfg(test)]
#[path = "j6_9_state_tests.rs"]
mod j6_9_state_tests;

#[cfg(test)]
#[path = "c5_playhead_move_tests.rs"]
mod c5_playhead_move_tests;

#[cfg(test)]
#[path = "g2_4_noise_dialog_tests.rs"]
mod g2_4_noise_dialog_tests;

#[cfg(test)]
#[path = "d5_drop_notice_tests.rs"]
mod d5_drop_notice_tests;

#[cfg(test)]
#[path = "c3_playhead_snap_tests.rs"]
mod c3_playhead_snap_tests;

#[cfg(test)]
#[path = "issue1173_tests.rs"]
mod issue1173_tests;

#[cfg(test)]
#[path = "d2_new_from_clip_tests.rs"]
mod d2_new_from_clip_tests;

#[cfg(test)]
#[path = "e5_repeat_dialog_tests.rs"]
mod e5_repeat_dialog_tests;

#[cfg(test)]
#[path = "e6_effect_preview_tests.rs"]
mod e6_effect_preview_tests;

#[cfg(test)]
#[path = "issue1594_tests.rs"]
mod issue1594_tests;

#[cfg(test)]
#[path = "issue1784_tests.rs"]
mod issue1784_tests;

#[cfg(test)]
#[path = "save_as_tests.rs"]
mod save_as_tests;

#[cfg(test)]
#[path = "k4_8_check_fix_tests.rs"]
mod k4_8_check_fix_tests;

#[cfg(test)]
#[path = "k3_4_check_nav_tests.rs"]
mod k3_4_check_nav_tests;

#[cfg(test)]
#[path = "k3_7_pin_tests.rs"]
mod k3_7_pin_tests;

#[cfg(test)]
#[path = "check_verify_boundary_tests.rs"]
mod check_verify_boundary_tests;

#[cfg(test)]
#[path = "c4_spectral_app_tests.rs"]
mod c4_spectral_app_tests;

#[cfg(test)]
#[path = "m4_large_tests.rs"]
mod m4_large_tests;

#[cfg(test)]
#[path = "pr4_parity_tests.rs"]
mod pr4_parity_tests;

#[cfg(test)]
#[path = "s5_6_recovery_roots_tests.rs"]
mod s5_6_recovery_roots_tests;

#[cfg(test)]
#[path = "l5_5_find_tests.rs"]
mod l5_5_find_tests;

#[cfg(all(test, unix))]
#[path = "app/clip_source_tests.rs"]
mod clip_source_tests;

#[cfg(test)]
mod check_here_tests;
#[cfg(test)]
mod dialog_cancel_tests;
#[cfg(test)]
#[path = "app/dialog_enter_tests.rs"]
mod dialog_enter_tests;
#[cfg(test)]
#[path = "app/dialog_esc_tests.rs"]
mod dialog_esc_tests;
#[cfg(test)]
mod dialog_keys_tests;
#[cfg(test)]
#[path = "app/dialog_place_tests.rs"]
mod dialog_place_tests;
#[cfg(test)]
#[path = "app/dialog_quit_enter_tests.rs"]
mod dialog_quit_enter_tests;
#[cfg(test)]
mod dialog_resize_tests;
#[cfg(test)]
mod dialog_tests;
#[cfg(test)]
mod dialog_text_tests;
#[cfg(test)]
mod ux_close_all_tests;
#[cfg(test)]
mod ux_close_tests;
#[cfg(test)]
mod ux_dialog_tests;
#[cfg(test)]
mod ux_effect_tests;
#[cfg(test)]
mod ux_hud_place_tests;
#[cfg(test)]
mod ux_hud_tests;
#[cfg(test)]
mod ux_menu_edges_tests;
#[cfg(test)]
mod ux_probe_tests;
#[cfg(test)]
mod ux_status_tests;
