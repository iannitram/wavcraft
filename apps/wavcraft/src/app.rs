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
mod editor_canvas;
use self::editor_canvas::EditorCtx;
mod files_ui;
use self::files_ui::FilesPanelEvents;
mod preferences_pages;
use self::editor_canvas::{panel_body_width, panel_menu_button};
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
                let mac = cfg!(target_os = "macos");
                let has_doc = self.editor.is_some() && self.saving.is_none();
                let busy = self.saving.is_some() || self.making.is_some() || self.save_all.is_some();
                let open = egui::Button::new(menus::bar::OPEN.label()).shortcut_text(self.keymap.menu_text(Command::Open, mac));
                if ui.add(open).clicked() {
                    self.pick_file(ui.ctx());
                }
                ui.menu_button(menus::bar::OPEN_RECENT.label(), |ui| self.recent_menu(ui));
                ui.menu_button(menus::bar::OPEN_APPEND.label(), |ui| {
                    let free = self.appending.is_none() && self.making.is_none() && self.saving.is_none();
                    if ui.add_enabled(self.editor.is_some() && free, egui::Button::new(menus::bar::TO_CURRENT.label())).clicked() {
                        ui.close();
                        self.pick_append(false, ui.ctx());
                    }
                    if ui.add_enabled(free, egui::Button::new(menus::bar::TO_NEW.label())).clicked() {
                        ui.close();
                        self.pick_append(true, ui.ctx());
                    }
                });
                ui.menu_button(menus::bar::NEW.label(), |ui| {
                    if ui.button(menus::bar::AUDIO_FILE.label()).clicked() {
                        self.new_audio = Some(NewAudio::default());
                        ui.close();
                    }
                    if menus::bar::NEW_SESSION.offered_in(v1::RELEASE) && ui.button(menus::bar::NEW_SESSION.label()).clicked() {
                        self.mtv.request_new_session();
                        ui.close();
                    }
                });
                ui.separator();
                if ui
                    .add_enabled(has_doc, egui::Button::new(menus::bar::CLOSE.label()).shortcut_text(self.keymap.menu_text(Command::Close, mac)))
                    .clicked()
                {
                    ui.close();
                    if let Err(e) = self.close_doc() {
                        self.error = Some(e);
                    }
                }
                if ui.add_enabled(self.editor.is_some() && !busy, egui::Button::new(menus::bar::CLOSE_ALL.label())).clicked()
                    && let Err(e) = self.close_all_docs(true)
                {
                    self.error = Some(e);
                }
                ui.separator();
                let (save, save_as) = (self.keymap.menu_text(Command::Save, mac), self.keymap.menu_text(Command::SaveAs, mac));
                if ui.add_enabled(has_doc, egui::Button::new(menus::bar::SAVE.label()).shortcut_text(save)).clicked()
                    && let Err(e) = self.save(ui.ctx(), false, None, false)
                {
                    self.error = Some(e);
                }
                if ui.add_enabled(has_doc, egui::Button::new(menus::bar::SAVE_AS.label()).shortcut_text(save_as)).clicked() {
                    self.open_export_dialog();
                    ui.close();
                }
                let has_sel = has_doc && self.selection.start() < self.selection.end();
                if ui.add_enabled(has_sel, egui::Button::new(menus::bar::SAVE_SELECTION.label())).clicked()
                    && let Err(e) = self.save_copy(ui.ctx(), true, None)
                {
                    self.error = Some(e);
                }
                if ui.add_enabled(self.editor.is_some() && !busy, egui::Button::new(menus::bar::SAVE_ALL.label())).clicked()
                    && let Err(e) = self.save_all_docs(true)
                {
                    self.error = Some(e);
                }
                ui.menu_button(menus::bar::SAMPLE_TYPE.label(), |ui| {
                    ui.menu_radio_value(&mut self.save_type, None, menus::bar::KEEP_SAMPLE_TYPE.label());
                    for ty in [SampleType::Int16, SampleType::Int24, SampleType::Int32, SampleType::Float32] {
                        ui.menu_radio_value(&mut self.save_type, Some(ty), ty.describe());
                    }
                    ui.label(menus::bar::FLAC_NOTE.label());
                });
                let mut meta = self.include_meta;
                if ui
                    .add_enabled(has_doc, Edged(egui::Checkbox::new(&mut meta, menus::bar::INCLUDE_METADATA.label())))
                    .on_hover_text("Applies to Save and Save As for this file (WAV); off writes only the audio")
                    .changed()
                {
                    self.set_include_meta(meta);
                }
                ui.separator();
                ui.menu_button(menus::bar::IMPORT.label(), |ui| {
                    if ui.button(menus::bar::IMPORT_FILE.label()).on_hover_text("Add files to the Files panel without opening them").clicked() {
                        self.pick_import();
                        ui.close();
                    }
                    if ui
                        .button(menus::bar::RAW_DATA.label())
                        .on_hover_text("Open a file with no header: say its rate, channels and sample format")
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new().pick_file() {
                            self.raw_import = Some(RawDialog::new(path));
                        }
                        ui.close();
                    }
                });
                ui.menu_button(menus::bar::EXPORT.label(), |ui| {
                    if ui.add_enabled(has_doc, egui::Button::new(menus::bar::IMPORT_FILE.label())).clicked()
                        && let Err(e) = self.save_copy(ui.ctx(), false, None)
                    {
                        self.error = Some(e);
                    }
                });
                if menus::bar::NEW_SESSION.offered_in(v1::RELEASE) {
                    ui.separator();
                    let has_session = self.mtv.mt.is_some();
                    if ui.add_enabled(has_session, egui::Button::new(menus::bar::SAVE_SESSION.label())).clicked() {
                        self.mtv.save_session_dialog(false);
                        ui.close();
                    }
                    if ui.add_enabled(has_session, egui::Button::new(menus::bar::SAVE_SESSION_AS.label())).clicked() {
                        self.mtv.save_session_dialog(true);
                        ui.close();
                    }
                    if ui.button(menus::bar::OPEN_SESSION.label()).clicked() {
                        if let Some(p) = MtView::pick_session_file() {
                            self.open_multitrack_session(&p);
                        }
                        ui.close();
                    }
                }
                ui.separator();
                if ui.add_enabled(self.editor.is_some() && !busy, egui::Button::new(menus::bar::RUN_SCRIPT.label())).clicked() {
                    ui.close();
                    self.pick_run_script(ui.ctx());
                }
                if menus::bar::BATCH.offered_in(v1::RELEASE) && ui.button(menus::bar::BATCH.label()).clicked() {
                    self.batch.open = true;
                }
                ui.separator();
                let idle = !self.rec.is_active() && self.opening.is_none() && self.saving.is_none();
                if ui.add_enabled(idle, egui::Button::new(menus::bar::NEW_RECORDING.label())).clicked() {
                    self.rec.dialog = Some(self.rec.start_format(self.rec.device_channels()));
                }
                if ui.add_enabled(idle, egui::Button::new(menus::bar::RECORD_NOW.label()).shortcut_text("Shift+Space")).clicked() {
                    let _ = self.quick_record();
                }
                ui.separator();
                let now = tr_args("file.session_folder_tip", &[&self.sessions.path.display().to_string()]);
                if ui.button(menus::bar::SESSION_FOLDER.label()).on_hover_text(&now).clicked() {
                    self.pick_session_folder();
                }
                if ui.button(menus::bar::DEFAULT_SESSION_FOLDER.label()).on_hover_text(default_sessions_root().display().to_string()).clicked() {
                    self.set_session_folder(None);
                }
                ui.separator();
                if ui.button(menus::bar::EXPORT_SETTINGS.label()).on_hover_text("Settings, shortcut changes and workspaces in one file").clicked()
                    && let Some(path) = rfd::FileDialog::new().set_file_name("wavcraft-settings.wavset").save_file()
                    && let Err(e) = self.export_settings(&path)
                {
                    self.error = Some(e);
                }
                if ui.button(menus::bar::IMPORT_SETTINGS.label()).on_hover_text("The file is checked whole before anything is replaced").clicked()
                    && let Some(path) = rfd::FileDialog::new().add_filter("WavCraft settings", &["wavset"]).pick_file()
                {
                    let _ = self.import_settings(&path);
                }
                if ui.button(menus::bar::RESTORE_DEFAULTS.label()).clicked() {
                    self.confirm_reset_prefs = true;
                }
                ui.separator();
                if ui.button(menus::bar::QUIT.label()).clicked() {
                    ui.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            crate::menu_keys::bar_menu(ui, menus::bar::EDIT.label(), |ui| self.edit_menu(ui));
            if menus::bar::MULTITRACK.offered_in(v1::RELEASE) {
                crate::menu_keys::bar_menu(ui, menus::bar::MULTITRACK.label(), |ui| {
                    let has = self.mtv.mt.as_ref().is_some_and(|m| m.clip_count() > 0);
                    let norm = self.mtv.mix_normalize.then_some(-1.0);
                    ui.menu_checkbox(&mut self.mtv.mix_normalize, menus::bar::NORMALIZE_MIXDOWN.label());
                    if ui.add_enabled(has, egui::Button::new(menus::bar::MIXDOWN_SESSION.label())).clicked() {
                        if let Err(e) = self.start_mixdown(false, norm, ui.ctx()) {
                            self.error = Some(e);
                        }
                        ui.close();
                    }
                    let picked = has && !self.mtv.sel_clips.is_empty();
                    if ui
                        .add_enabled(picked, egui::Button::new(menus::bar::MIXDOWN_CLIPS.label()))
                        .on_hover_text("Click clips in the Multitrack editor to pick them")
                        .clicked()
                    {
                        if let Err(e) = self.start_mixdown(true, norm, ui.ctx()) {
                            self.error = Some(e);
                        }
                        ui.close();
                    }
                });
            }
            if v1::offered(Feature::Multitrack) && self.mtv.show {
                let has_sel = self.mtv.has_selected_clips();
                crate::menu_keys::bar_menu(ui, "Clip", |ui| {
                    if ui.add_enabled(has_sel, egui::Button::new("Nudge Left").shortcut_text("Alt+Left")).clicked() {
                        self.mtv.nudge_selected(false);
                        ui.close();
                    }
                    if ui.add_enabled(has_sel, egui::Button::new("Nudge Right").shortcut_text("Alt+Right")).clicked() {
                        self.mtv.nudge_selected(true);
                        ui.close();
                    }
                });
            }
            // Audition's order: File, Edit, Multitrack, Clip, Effects, Favorites, View, Window, Help.
            crate::menu_keys::bar_menu(ui, menus::bar::EFFECTS.label(), |ui| self.effects_menu(ui));
            crate::menu_keys::bar_menu(ui, menus::bar::FAVORITES.label(), |ui| self.favorites_menu(ui));
            crate::menu_keys::bar_menu(ui, menus::bar::VIEW.label(), |ui| {
                // The interface's face (M1.4): Studio or Podcast, a radio choice like the toolbar's switch.
                let mut face_choice = None;
                for (face, label) in faces::FACE_SWITCH {
                    if ui.menu_radio(self.face == face, label).clicked() {
                        face_choice = Some(face);
                    }
                }
                if let Some(face) = face_choice {
                    let r = self.set_face(face);
                    self.report(r);
                }
                ui.separator();
                // With no other editor to choose, the lone radio is left out.
                let choice = offered::editor_choice(v1::RELEASE);
                let mut switched = choice && ui.menu_radio_value(&mut self.mtv.show, false, menus::bar::WAVEFORM_EDITOR.label()).clicked();
                if menus::bar::MULTITRACK_EDITOR.offered_in(v1::RELEASE) {
                    switched |= ui.menu_radio_value(&mut self.mtv.show, true, menus::bar::MULTITRACK_EDITOR.label()).clicked();
                }
                if switched {
                    self.cdv.show = false;
                }
                if menus::bar::CD_LAYOUT.offered_in(v1::RELEASE) {
                    ui.menu_radio_value(&mut self.cdv.show, true, menus::bar::CD_LAYOUT.label());
                }
                if self.clip_edit.is_some() && ui.button(menus::bar::RETURN_TO_SESSION.label()).clicked() {
                    let r = self.return_to_session(ui.ctx()).map(|_| ());
                    self.report(r);
                }
                // Up here, so that the way back from the HUD's Hide is in sight in a small window.
                let mut hud = self.settings.show_hud;
                if ui.menu_checkbox(&mut hud, menus::bar::SHOW_HUD.label()).changed() {
                    self.set_show_hud(hud);
                }
                ui.separator();
                self.frequency_scale_menu(ui);
                self.spectral_menu(ui);
                ui.separator();
                ui.menu_button(menus::bar::PLAYBACK_RESAMPLING.label(), |ui| {
                    for q in [Quality::High, Quality::Fast] {
                        let label = if q == Quality::High { menus::bar::HIGH_QUALITY.label() } else { menus::bar::FAST.label() };
                        if ui
                            .menu_radio(self.settings.playback_quality == q, label)
                            .on_hover_text("Used when the file's sample rate differs from the output device's")
                            .clicked()
                        {
                            let r = self.pref_set("playback_quality", q.as_str());
                            self.report(r);
                        }
                    }
                });
                ui.separator();
                let mut chosen = self.view_command_rows(ui);
                // Zoom to Time (f69): recall a slot, or store the view's time in one.
                let (open, mut set_slot) = (self.doc.is_some(), None);
                ui.menu_button(menus::bar::ZOOM_TO_TIME.label(), |ui| {
                    for (slot, id) in actions::ZOOM_PRESET_ACTIONS.into_iter().enumerate() {
                        let secs = self.settings.zoom_presets.0[slot];
                        if ui.add_enabled(open, egui::Button::new(format!("Slot {}: {}", slot + 1, slot_text(secs)))).clicked() {
                            chosen = Some(id);
                        }
                    }
                    ui.separator();
                    for slot in 0..wavcraft_core::view::ZOOM_SLOTS {
                        if ui.add_enabled(open, egui::Button::new(format!("Set Slot {} from View", slot + 1))).clicked() {
                            set_slot = Some(slot);
                        }
                    }
                });
                if let Some(slot) = set_slot {
                    let _ = self.set_zoom_slot(slot);
                }
                if let Some(id) = chosen {
                    let _ = self.run_action(id, ui.ctx());
                }
                // Snapping (f09, f49): one switch per target, shared with the ruler's menu.
                let mut snap_chosen = None;
                ui.menu_button(menus::bar::SNAPPING.label(), |ui| snap_chosen = snap_items(ui, &self.settings.snap, &self.keymap));
                if let Some(id) = snap_chosen {
                    self.toggle_snap_menu(id);
                }
                ui.separator();
                let mut picked = None;
                let mut open_custom = false;
                ui.menu_button(menus::bar::TIME_DISPLAY.label(), |ui| {
                    for f in TimeFormat::ALL {
                        let shown = if matches!(f, TimeFormat::Custom(_)) { TimeFormat::Custom(self.settings.custom_fps) } else { f };
                        if ui.menu_radio(self.time_format.name() == f.name(), shown.menu_with_rate()).clicked() {
                            if matches!(f, TimeFormat::Custom(_)) {
                                open_custom = true;
                            } else {
                                picked = Some(f);
                            }
                            ui.close();
                        }
                    }
                });
                if let Some(f) = picked {
                    self.set_time_format(f);
                }
                if open_custom {
                    let _ = self.run_action(ActionId::TimeCustom, ui.ctx());
                }
                ui.menu_checkbox(&mut self.show_metadata, menus::bar::METADATA_PANEL.label());
                ui.separator();
                for (id, label) in [
                    (ActionId::ViewSyncSelection, menus::bar::SYNC_SELECTION.label()),
                    (ActionId::ViewSyncZoom, menus::bar::SYNC_ZOOM.label()),
                    (ActionId::ViewSyncPlayhead, menus::bar::SYNC_PLAYHEAD.label()),
                ] {
                    let s = self.settings.sync;
                    let mut on = match id {
                        ActionId::ViewSyncSelection => s.selection,
                        ActionId::ViewSyncZoom => s.zoom,
                        _ => s.playhead,
                    };
                    if ui.menu_checkbox(&mut on, label).changed() {
                        self.toggle_sync(id);
                    }
                }
                ui.separator();
                let mut chosen_language = None;
                let languages = offered::languages(v1::RELEASE);
                if languages.len() > 1 {
                    ui.menu_button(menus::bar::LANGUAGE.label(), |ui| {
                        for code in languages {
                            if ui.selectable_label(i18n::language() == code, tr(&format!("language.{code}"))).clicked() {
                                chosen_language = Some(code);
                                ui.close();
                            }
                        }
                    });
                }
                if let Some(code) = chosen_language {
                    self.set_language(code);
                }
            });
            crate::menu_keys::bar_menu(ui, menus::bar::WINDOW.label(), |ui| {
                let offered: Vec<&panels::PanelInfo> = panels::REGISTRY.iter().filter(|p| self.panels.offers(p.id)).collect();
                for p in offered {
                    let mut shown = self.panels.is_shown(p.id);
                    // The Editor is always shown (A029): its entry is a fixed tick, and below it maximises.
                    if ui.add_enabled(panels::is_closable(p.id), Edged(egui::Checkbox::new(&mut shown, p.title))).changed()
                        && self.choose_panel(p.id, shown)
                    {
                        ui.close();
                    }
                }
                let editor_max = self.layout.maximized(&self.panels) == Some(panels::EDITOR);
                if ui.button(if editor_max { menus::bar::RESTORE_EDITOR.label() } else { menus::bar::MAXIMIZE_EDITOR.label() }).clicked() {
                    self.layout.toggle_maximize(panels::EDITOR);
                    ui.close();
                }
                if menus::bar::MIXER_PANEL.offered_in(v1::RELEASE) {
                    ui.menu_checkbox(&mut self.show_mixer, menus::bar::MIXER_PANEL.label());
                }
                let mut levels = self.meters.show_levels;
                if ui.menu_checkbox(&mut levels, menus::bar::LEVELS.label()).changed() {
                    self.set_show_levels(levels);
                }
                let mut on = self.meter_input;
                if ui
                    .menu_checkbox(&mut on, menus::bar::METER_INPUT.label())
                    .on_hover_text("Show the input device's level in the Levels panel while nothing plays. Nothing is recorded.")
                    .changed()
                {
                    self.set_meter_input(on);
                }
                if ui.button(menus::bar::MIC_CHECK.label()).clicked() {
                    self.mic_dialog.get_or_insert(MicDialog { secs: 5.0, result: None });
                    ui.close();
                }
                ui.menu_checkbox(&mut self.meters.show_stats, menus::bar::AMPLITUDE_STATS.label());
                ui.add_enabled_ui(self.editor.is_some(), |ui| ui.menu_checkbox(&mut self.stats.show, menus::bar::SAMPLE_STATS.label()));
                ui.separator();
                menu_scroll::submenu(ui, menus::bar::WORKSPACE.label(), |ui| self.workspace_menu(ui));
                if ui.button(menus::bar::RESET_PANELS.label()).clicked() {
                    self.layout = Layout::default();
                    self.save_panels();
                    ui.close();
                }
            });
            if menus::bar::VIDEO.offered_in(v1::RELEASE) {
                crate::menu_keys::bar_menu(ui, menus::bar::VIDEO.label(), |ui| {
                    if ui.add_enabled(self.editor.is_some(), egui::Button::new(menus::bar::ATTACH_VIDEO.label())).clicked() {
                        self.pick_video(ui.ctx());
                    }
                    if ui.add_enabled(self.video.is_some(), egui::Button::new(menus::bar::DETACH_VIDEO.label())).clicked() {
                        self.drop_video();
                    }
                    ui.menu_checkbox(&mut self.show_video, menus::bar::VIDEO_PANEL.label());
                });
            }
            crate::menu_keys::bar_menu(ui, menus::bar::HELP.label(), |ui| {
                if ui.button(menus::bar::KEYBOARD_SHORTCUTS.label()).clicked() {
                    self.show_shortcuts = true;
                    ui.close();
                }
                if ui.button(menus::bar::ABOUT.label()).clicked() {
                    self.show_about = true;
                }
            });
            if self.settings.layout_style != settings::LayoutStyle::Workbench {
                let label = if self.player.is_playing() {
                    menus::bar::STOP.label()
                } else if self.transport.mode == Mode::Paused {
                    menus::bar::RESUME.label()
                } else {
                    menus::bar::PLAY.label()
                };
                let playable = self.doc.is_some() || self.mtv.show || self.player.is_playing();
                if ui.add_enabled(playable && !self.rec.is_active(), egui::Button::new(label)).on_hover_text("Space").clicked() {
                    self.toggle_play();
                }
                if self.rec.is_active() {
                    if ui.button(menus::bar::STOP_RECORDING.label()).clicked() {
                        self.finish_recording(true, ui.ctx());
                    }
                    let label = if self.rec.is_paused() { menus::bar::RESUME_RECORDING.label() } else { menus::bar::PAUSE_RECORDING.label() };
                    if ui.button(label).on_hover_text("Space").clicked() {
                        self.rec.set_paused(!self.rec.is_paused());
                    }
                } else if self.rec.is_armed() {
                    if ui.button(menus::bar::CANCEL_TIMED_RECORDING.label()).clicked() {
                        self.rec.disarm();
                    }
                } else if ui
                    .add_enabled(self.opening.is_none() && self.saving.is_none(), egui::Button::new(menus::bar::RECORD.label()))
                    .on_hover_text("New Recording (Shift+Space records at once with the last settings)")
                    .clicked()
                {
                    self.rec.dialog = Some(self.rec.start_format(self.rec.device_channels()));
                }
                let mut m = self.player.metronome();
                let mut changed = ui
                    .menu_checkbox(&mut m.on, menus::bar::METRONOME.label())
                    .on_hover_text("A click on each beat of the document's tempo, in the playback only")
                    .changed();
                if m.on {
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut m.volume)
                                .range(0.0..=1.0)
                                .speed(0.01)
                                .fixed_decimals(2)
                                .prefix(menus::bar::METRONOME_VOLUME.label()),
                        )
                        .changed();
                    changed |=
                        ui.add(egui::DragValue::new(&mut m.count_in_bars).range(0..=16).suffix(menus::bar::METRONOME_COUNT_IN.label())).changed();
                }
                if changed {
                    self.set_metronome(m);
                }
            }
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
        let mut cancel_job = false;
        let mut cancel_open = false;
        // The whole bar answers a right-click with the menu of fields; registered first, so the
        // labels drawn after it keep their own hover text.
        let top = ui.available_rect_before_wrap();
        let bar = Rect::from_min_size(top.min, vec2(top.width(), ui.spacing().interact_size.y + theme::metrics().space_xs));
        let menu = ui.interact(bar, ui.id().with("status-menu"), Sense::click());
        let mut changed = false;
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
        let mut convert = false;
        let fields = self.settings.status_fields;
        let free = if self.doc.is_some() && fields.is_shown(StatusField::FreeSpace) { Some(self.free_space_now()) } else { None };
        ui.horizontal(|ui| {
            // Progress and the recording line take the bar; a refusal made meanwhile still shows.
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
            } else if self.transcript_run.running() {
                ui.spinner();
                let progress = self.transcript_run.progress();
                ui.label(format!("Transcribe… {:.0}%", progress * 100.0));
                ui.add(egui::ProgressBar::new(progress).desired_width(theme::metrics().progress_width));
                if ui.button("Cancel").clicked() {
                    self.transcript_run.cancel();
                }
            } else if self.check_run.running() {
                ui.spinner();
                let progress = self.check_run.progress();
                ui.label(format!("Run Episode Check… {:.0}%", progress * 100.0));
                ui.add(egui::ProgressBar::new(progress).desired_width(theme::metrics().progress_width));
                if ui.button("Cancel").clicked() {
                    self.check_run.cancel();
                }
            } else if self.check_run.stale_for(self.doc_id, self.editor.as_ref().map(|e| e.history.current())) {
                ui.label("Episode Check report is stale; run it again");
            } else if let Some(e) = self.transcript_run.error().or_else(|| self.check_run.error()) {
                ui.colored_label(theme::pal().cursor, e);
            } else if let Some(i) = &self.inserting {
                ui.spinner();
                ui.label(format!("Inserting {}… {}%", i.path.display(), i.progress.load(Ordering::Relaxed) / 10));
                status_bits::job_progress(ui, u64::from(i.progress.load(Ordering::Relaxed)));
            } else if let Some(s) = &self.saving {
                ui.spinner();
                ui.label(tr_args("status.saving", &[&s.path.display().to_string(), &(s.progress.load(Ordering::Relaxed) / 10).to_string()]));
                status_bits::job_progress(ui, u64::from(s.progress.load(Ordering::Relaxed)));
                if let Some(cancel) = &s.cancel
                    && ui.button("Cancel").on_hover_text("Stop saving: the file on disk stays as it was").clicked()
                {
                    cancel.store(true, Ordering::Relaxed);
                }
            } else if let Some(b) = &self.batch_write {
                ui.spinner();
                ui.label(format!("{}… {}%", b.what, b.progress.load(Ordering::Relaxed) / 10));
                status_bits::job_progress(ui, u64::from(b.progress.load(Ordering::Relaxed)));
            } else if let Some(a) = &self.appending {
                ui.spinner();
                ui.label(format!("Open Append: {} file(s)… {}%", a.paths, a.progress.load(Ordering::Relaxed) / 10));
                status_bits::job_progress(ui, u64::from(a.progress.load(Ordering::Relaxed)));
                if ui.button("Cancel").clicked() {
                    a.cancel.store(true, Ordering::Relaxed);
                }
            } else if let Some(m) = &self.making {
                ui.spinner();
                ui.label(format!("{}… {}%", m.what, m.progress.load(Ordering::Relaxed) / 10));
                status_bits::job_progress(ui, u64::from(m.progress.load(Ordering::Relaxed)));
            } else if self.rebuilding.is_some() {
                ui.spinner();
                ui.label(tr("status.updating"));
            } else if let Some(e) = &self.error {
                status_bits::error_line(ui, e, self.error_short.as_ref());
            } else if let Some(n) = &self.notice {
                ui.label(n);
            } else if let Some(doc) = &self.doc {
                let rate = doc.sample_rate();
                let mut first = true;
                let mut gap = |ui: &mut egui::Ui| {
                    if !first {
                        ui.separator();
                    }
                    first = false;
                };
                for field in StatusField::ALL {
                    if !fields.is_shown(field) {
                        continue;
                    }
                    let text = match field {
                        StatusField::Name => doc.name().to_string(),
                        StatusField::Format => format!("{:?}", doc.info.format),
                        StatusField::SampleRate => format!("{rate} Hz"),
                        StatusField::BitDepth => statusbar::sample_label(doc.info.sample_format).to_string(),
                        StatusField::Channels => format!("{} ch", doc.channels()),
                        StatusField::FileSize => format!(
                            "{} uncompressed",
                            wavcraft_core::space::format_bytes(statusbar::uncompressed_bytes(
                                doc.frames() as u64,
                                doc.channels() as u64,
                                doc.info.sample_format
                            ))
                        ),
                        StatusField::Duration => self.fmt_time(doc.frames()),
                        StatusField::FreeSpace => match free.flatten() {
                            Some(bytes) => format!("{} free", wavcraft_core::space::format_bytes(bytes)),
                            None => "free space unknown".to_string(),
                        },
                        StatusField::Selection if self.selection.is_empty() => tr_args("status.cursor", &[&self.fmt_time(self.selection.start())]),
                        StatusField::Selection => {
                            format!("Selection {} – {}", self.fmt_time(self.selection.start()), self.fmt_time(self.selection.end()))
                        }
                        StatusField::SelectionLength if self.selection.is_empty() => continue,
                        StatusField::SelectionLength => format!("Length {}", self.fmt_time(self.selection.end() - self.selection.start())),
                        StatusField::Output => {
                            gap(ui);
                            match &self.player.error {
                                Some(e) => ui.colored_label(theme::pal().cursor, tr_args("status.no_sound", &[e])),
                                None if self.player.failed() => ui.colored_label(theme::pal().cursor, tr("status.no_sound_stopped")),
                                None => {
                                    let i = self.player.info();
                                    if i.resampling {
                                        ui.label(format!(
                                            "Out: {} ({} -> {} Hz, {})",
                                            self.player.device,
                                            i.doc_rate,
                                            i.device_rate,
                                            i.quality.as_str()
                                        ))
                                    } else {
                                        ui.label(tr_args("status.out", &[&self.player.device]))
                                    }
                                }
                            };
                            continue;
                        }
                    };
                    gap(ui);
                    if matches!(field, StatusField::Format | StatusField::BitDepth) {
                        // The sample type (f76): double-click opens Convert Sample Type.
                        let r = ui.add(egui::Label::new(text).sense(Sense::click())).on_hover_text("Double-click to convert the sample type");
                        convert |= r.double_clicked();
                    } else {
                        ui.label(text);
                    }
                }
                // What was wrong with the file that still opened: the first in the bar, all of
                // them on hover. Always shown, whichever fields are.
                // The transport and the last operation (A327), then what is under the pointer (A079).
                let transport = match self.transport.mode {
                    Mode::Playing => "Playing",
                    Mode::Paused => "Paused",
                    Mode::Stopped => "Stopped",
                };
                gap(ui);
                ui.label(transport);
                if let Some((what, took)) = &self.last_op {
                    gap(ui);
                    ui.label(format!("· {what}: {}", readout::duration_text(took.as_millis() as u64)))
                        .on_hover_text("How long the last operation took");
                }
                if let Some(r) = &self.pointer {
                    gap(ui);
                    let sample = r.channel().and_then(|c| self.sample_at(c, r.frame));
                    ui.label(r.text(rate, sample));
                }
                if let Some(first_warning) = doc.warnings().first() {
                    gap(ui);
                    ui.colored_label(theme::pal().cursor, format!("Warning: {first_warning}")).on_hover_text(doc.warnings().join("\n"));
                }
            } else if self.editor.is_some() {
                ui.label(format!("{} (no audio yet): paste into it, or File › Save As once it has some", path_name(&self.doc_path)));
            } else {
                ui.label(tr("status.hint"));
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
        begin_escape(&ctx, self.shortcut_dialog.as_ref().is_some_and(|d| d.capturing()));
        self.check_run.poll();
        self.expire_refusal();
        self.apply_look(&ctx);
        // A delete question answers Escape first.
        self.delete_escape(&ctx);
        // Before anything reads the keys: an open menu takes its own.
        crate::menu_keys::before_draw(&ctx);
        if self.rec.is_active() {
            // Closing the window ends the take cleanly; a kill is covered by the header.
            if ctx.input(|i| i.viewport().close_requested()) && !self.quit_keeps_take() {
                self.finish_recording(false, &ctx);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        self.rec.recordings_folder = self.settings.recordings_folder.clone();
        if let Some(fmt) = self.rec.dialog(&ctx, self.editor.is_some()) {
            // Errors show in the status bar.
            match self.rec.dialog_mode {
                Some(mode) if self.editor.is_some() => {
                    let _ = self.start_recording_into(fmt, mode, self.rec.dialog_target, DEFAULT_PREROLL_MS);
                }
                _ => {
                    let _ = self.start_recording(fmt);
                }
            }
        }
        // Running work is asked about first; the unsaved prompts wait for that answer.
        self.quit_prompts(&ctx);
        claim_escape(&ctx);
        self.open_prompt_dialog(&ctx);
        self.export_window(&ctx);
        self.transcript_confirm_window(&ctx);
        // An open menu keeps the keys: none of them reaches the file behind it.
        let menu_open = menu_scroll::holds_keys(&ctx);
        if !menu_open {
            self.selection_keys(&ctx);
        }
        // Up and Down belong to the History panel while one of its rows has focus (before the
        // action table gets them: there they pick the left or right channel).
        if self.history_focus && !menu_open && self.saving.is_none() && self.running.is_none() {
            let (up, down) =
                ctx.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, Key::ArrowUp), i.consume_key(egui::Modifiers::NONE, Key::ArrowDown)));
            if let Some(to) = (up || down).then(|| self.history_arrow(down, &ctx)).flatten() {
                self.history_refocus = Some(to);
            }
        }
        let typing = ctx.egui_wants_keyboard_input() || self.float_typing || self.float_other_focus;
        // Shift+Space: record now (C031); while recording it stops the take.
        if !typing && !menu_open && consume_record_now(&ctx) {
            self.record_now(&ctx);
        }
        // While the shortcuts dialog waits for a chord, or its search box has the keyboard, keys
        // are not commands (f46).
        let keys_for_dialog =
            self.shortcut_dialog.as_ref().is_some_and(|d| d.capturing()) || (self.shortcut_dialog.is_some() && ctx.egui_wants_keyboard_input());
        let pressed = if keys_for_dialog || menu_open {
            Vec::new()
        } else if self.float_other_focus {
            pressed_commands_with_focus(&ctx, &self.keymap, self.float_typing, true)
        } else {
            pressed_commands(&ctx, &self.keymap, self.float_typing)
        };
        for command in pressed {
            if let Err(e) = self.run_command(command, &ctx) {
                // A key that can't act now (no file open, a save running) is not an error to show,
                // except a failed save, which the old key handler reported, and a refused Close.
                if matches!(command, Command::Save | Command::SaveAs) || (command == Command::Close && self.editor.is_some()) {
                    self.error = Some(e);
                }
            }
        }
        // The JKL shuttle (f36): J plays backward, K stops, L plays forward; K held with J or L crawls.
        if !typing {
            let (j_down, l_down) = ctx.input(|i| (i.key_down(Key::J), i.key_down(Key::L)));
            let nudge = self.transport.shuttle.nudge;
            if nudge != 0 && !self.hold.ctl_nudge && !(if nudge > 0 { l_down } else { j_down }) {
                self.release_nudge();
            }
        }
        if !menu_open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Comma)) {
            self.open_preferences();
        }
        // Shift held as the window comes up: reset the preferences (once).
        if self.shift_frames > 0 {
            self.shift_frames -= 1;
            if ctx.input(|i| i.modifiers.shift) {
                self.shift_frames = 0;
                if let Err(e) = self.reset_preferences() {
                    self.error = Some(e);
                }
            }
        }
        let (dropped, dropped_all, hovering, dropped_without_path, pointer_pos, pointer_released) = ctx.input(|i| {
            (
                dropped_path(&i.raw.dropped_files),
                dropped_paths(&i.raw.dropped_files),
                !i.raw.hovered_files.is_empty(),
                !i.raw.dropped_files.is_empty() && dropped_path(&i.raw.dropped_files).is_none(),
                i.pointer.hover_pos().or_else(|| i.pointer.latest_pos()),
                i.pointer.any_released(),
            )
        });
        let dragging_internal = self.drag_file.is_some();
        self.mtv.drop_hover_pos = if self.mtv.show && (hovering || dragging_internal) { pointer_pos } else { None };
        if let Some(drag) = &self.drag_file
            && let Some(pos) = pointer_pos
        {
            let m = theme::metrics();
            egui::Area::new(egui::Id::new("file-drag-ghost"))
                .interactable(false)
                .order(egui::Order::Tooltip)
                .fixed_pos(pos + vec2(m.space_l, m.space_l))
                .show(&ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| ui.label(format!("+ {}", drag.name)));
                });
        }
        if dragging_internal && pointer_released {
            if let Some(drag) = self.drag_file.take()
                && self.mtv.show
                && v1::offered(Feature::Multitrack)
                && let Some(target) = pointer_pos.and_then(|p| self.mtv.drop_target_at(p))
            {
                let res = if let Some(path) = drag.path {
                    self.mtv.insert_files_on_tracks_at(&[path], Some(target))
                } else if let Some(idx) = drag.doc_idx {
                    let doc = match self.docs.locate(idx) {
                        Where::Current => self.doc.clone(),
                        Where::Parked(p) => self.docs.parked().get(p).and_then(|s| s.doc.clone()),
                    };
                    match doc.as_ref() {
                        Some(d) => self.mtv.insert_document_at(d, Some(target)),
                        None => Err("no open audio document".to_string()),
                    }
                } else {
                    Ok(())
                };
                if let Err(e) = res {
                    self.error = Some(e);
                }
            }
            self.mtv.drop_hover_pos = None;
        }
        let dropped_on_files = self.face == settings::Face::Studio
            && self.settings.layout_style == settings::LayoutStyle::Workbench
            && self.workbench_left_top == WorkbenchLeftTop::Files
            && pointer_pos.is_some_and(|p| self.workbench_files_rect.is_some_and(|r| r.contains(p)));
        if let Some(sess_path) = dropped_all.iter().find(|p| wavcraft_core::sesx::is_session_path(p)).cloned()
            && v1::offered(Feature::Multitrack)
        {
            self.open_multitrack_session(&sess_path);
        } else if !dropped_all.is_empty() && dropped_on_files {
            for p in dropped_all {
                if let Err(e) = self.import_file(p) {
                    self.error = Some(e);
                }
            }
        } else if self.mtv.show && v1::offered(Feature::Multitrack) && !dropped_all.is_empty() {
            let target = pointer_pos.and_then(|p| self.mtv.drop_target_at(p));
            if let Err(e) = self.mtv.insert_files_on_tracks_at(&dropped_all, target) {
                self.error = Some(e);
            }
        } else if let Some(path) = dropped {
            self.request_open(vec![path]);
        } else if dropped_without_path {
            self.error = Some("The dropped item has no file path here, so it was not opened (use File › Open)".to_string());
        }
        if hovering {
            // The OS is carrying a file over the window: say what dropping does here.
            let drop_msg = if dropped_on_files {
                "Drop audio files to import into Files"
            } else if self.mtv.show && v1::offered(Feature::Multitrack) {
                "Drop audio files onto a track to insert into Multitrack"
            } else {
                "Drop a file to open it"
            };
            egui::Area::new(egui::Id::new("drop-hint")).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(
                &ctx,
                |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| ui.heading(drop_msg));
                },
            );
        }
        self.send_title(&ctx);

        if self.settings.layout_style == settings::LayoutStyle::Workbench {
            self.ui_workbench(ui);
        } else {
            egui::Panel::top("menu").show(ui, |ui| self.menu(ui));
            if self.docs.len(self.editor.is_some()) > 1 {
                egui::Panel::top("docs").show(ui, |ui| self.doc_tabs(ui));
            }
            self.editor_screen_rect = None;
            self.toolbar_rect = None;
            let toolbar = egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
            self.toolbar_rect = Some(toolbar.response.rect);
            egui::Panel::top("tools").show(ui, |ui| self.tools_bar(ui));
            // The Podcast face's step bar (M1.5): four step buttons under the toolbar.
            if self.face == settings::Face::Podcast {
                egui::Panel::top("step_bar").show(ui, |ui| self.step_bar(ui));
            }
            egui::Panel::bottom("status").show(ui, |ui| self.status(ui));
            // The Podcast face draws the editor and the step's own panel only (M1.6).
            let studio = self.face == settings::Face::Studio;
            if studio && self.meters.show_levels {
                egui::Panel::bottom("levels").resizable(true).show(ui, |ui| {
                    self.input_strip(ui);
                    self.meters.panel(ui);
                });
            }
            if studio && self.meters.show_stats {
                let target = self.editor.as_ref().map(|e| {
                    let state = e.history.current().clone();
                    let (range, scope) = if self.selection.is_empty() {
                        (0..state.len_frames(), "the whole file")
                    } else {
                        (self.selection.start() as u64..self.selection.end() as u64, "the selection")
                    };
                    (state, range, scope.to_string())
                });
                self.meters.stats_window(&ctx, target);
            }
            // In the Multitrack view the panel follows the session playhead through the Video track.
            let session_shot = if self.mtv.show {
                self.mtv.mt.as_ref().and_then(|m| {
                    let secs = if self.mtv.transport.is_playing() {
                        self.mtv.transport.position() as f64 / f64::from(m.rate())
                    } else {
                        m.playhead_seconds()
                    };
                    m.video_at(secs)
                })
            } else {
                None
            };
            if let Some(shot) = &session_shot {
                self.sync_session_video(&shot.path, &ctx);
            }
            if studio && self.show_video && self.video.is_some() {
                let secs = if session_shot.is_some() { session_shot.as_ref().map(|s| s.movie_secs) } else { self.playhead_secs() };
                if let Some(v) = self.video.as_mut() {
                    if let Some(secs) = secs {
                        v.follow(secs);
                    }
                    egui::Panel::right("video").default_size(theme::metrics().video_panel_width).show(ui, |ui| v.ui(ui));
                }
            }
            if studio {
                if self.show_metadata {
                    egui::Panel::right("metadata").default_size(theme::metrics().metadata_panel_width).show(ui, |ui| self.metadata_panel(ui));
                }
                if self.show_mixer && v1::offered(Feature::Multitrack) {
                    egui::Panel::bottom("mixer")
                        .resizable(true)
                        .default_size(theme::metrics().mixer_panel_height)
                        .show(ui, |ui| self.mixer.show(ui, self.mtv.mt.as_mut().map(|m| &mut m.session)));
                }
            }
            self.new_session_dialog(&ctx);
            self.mtv.props_ui(&ctx);
            self.mtv.rack_windows(&ctx);
            self.take_mt_request(&ctx);
            if let Some((track, i)) = self.mtv.edit_request.take() {
                let r = self.edit_clip_source(track, i, &ctx);
                self.report(r);
            }
            if self.clip_edit.is_some() && !self.mtv.show {
                egui::Panel::top("clip_edit_bar").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let name = self.clip_edit.as_ref().map(|c| c.name.clone()).unwrap_or_default();
                        ui.label(format!("Editing the source of clip \u{201c}{name}\u{201d}: its clips change when you return."));
                        if ui.button("Return to session").clicked() {
                            let r = self.return_to_session(&ctx).map(|_| ());
                            self.report(r);
                        }
                    });
                });
            }
            self.tab_rects.clear();
            self.zone_rects.clear();
            self.hover_next = None;
            let maximized = self.layout.maximized(&self.panels).filter(|id| studio && panels::is_movable(id)).map(String::from);
            if let Some(id) = maximized {
                // One docked panel fills the window; the tab strips are not drawn.
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(panels::by_id(&id).map_or("", |p| p.title));
                        if ui.small_button("Restore (`)").clicked() {
                            self.layout.restore();
                        }
                    });
                    ui.separator();
                    self.panel_body(&id, ui);
                    if ui.rect_contains_pointer(ui.max_rect()) {
                        self.hover_next = panels::by_id(&id).map(|p| p.id);
                    }
                });
            } else {
                if !studio {
                    self.step_panel(ui);
                } else if self.layout.maximized(&self.panels).is_none() {
                    self.dock_zone(ui, DockSide::Left);
                    self.dock_zone(ui, DockSide::Right);
                    self.dock_zone(ui, DockSide::Bottom);
                }
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
                    if self.cdv.show {
                        let current = self.editor.as_ref().map(|e| e.history.current().clone());
                        let (name, sessions) = (self.doc.as_ref().map(|d| d.name()).unwrap_or_default(), self.sessions.path.clone());
                        self.cdv.ui(ui, current, &name, &sessions);
                    } else if self.mtv.show {
                        let open_files = self.mt_open_file_entries();
                        self.mtv.ui(ui, self.doc.as_ref(), &open_files, self.settings.snap.enabled);
                    } else {
                        // M2: the Episode Map is across the top in both faces.
                        if self.editor_shows("waveform") || self.editor_shows("spectral") {
                            egui::Panel::top("wave-nav").show(ui, |ui| self.navigator(ui));
                        }
                        self.editor(ui);
                        // The divider or the display options changed: save once the pointer is up.
                        if self.spectral_dirty && !ui.ctx().input(|i| i.pointer.any_down()) {
                            self.save_spectral_now();
                        }
                    }
                });
                if self.layout.maximized(&self.panels).is_none() {
                    self.dividers(ui);
                }
            }
        }
        self.floating_windows(&ctx);
        self.keep_freq_axis(&ctx);
        self.insert_silence_dialog(&ctx);
        self.convert_dialogs(&ctx);
        self.shortcut_dialog_ui(&ctx);
        self.new_audio_dialog(&ctx);
        self.tempo_dialog(&ctx);
        self.effect_dialog_ui(&ctx);
        self.mic_check_dialog(&ctx);
        self.preferences_dialog(&ctx);
        match self.recovery.show(&ctx) {
            Some(Choice::Recover(i)) => {
                if let Err(e) = self.recover_session(i, &ctx) {
                    self.error = Some(e);
                }
            }
            Some(Choice::Discard(i)) => {
                if let Err(e) = self.discard_recovery(i) {
                    self.error = Some(e);
                }
            }
            Some(Choice::RecoverTake(i)) => {
                if let Err(e) = self.recover_take(i, &ctx) {
                    self.error = Some(e);
                }
            }
            Some(Choice::DiscardTake(i)) => {
                if let Err(e) = self.discard_take(i) {
                    self.error = Some(e);
                }
            }
            None => {}
        }
        self.rack_ui(&ctx);
        self.diagnostics_ui(&ctx);
        self.raw_import_dialog(&ctx);
        self.mix_paste_dialog(&ctx);
        self.custom_fps_dialog(&ctx);
        self.clear_history_prompt(&ctx);
        self.delete_prompt(&ctx);
        self.reset_prefs_prompt(&ctx);
        self.about_window(&ctx);
        self.shortcut_help_window(&ctx);
        self.metadata_display_dialog(&ctx);
        self.batch.ui(&ctx);
        self.draw_hud(&ctx);
        if self.face == settings::Face::Studio {
            let current = self.editor.as_ref().map(|e| e.history.current().clone());
            let scope = (!self.selection.is_empty()).then(|| self.selection_range());
            let (scan, nav) = self.stats.ui(&ctx, current.as_ref(), scope);
            if scan {
                self.start_stats(&ctx);
            }
            if let Some(nav) = nav {
                match self.stats_nav(nav) {
                    Ok(()) => self.error = None,
                    Err(e) => self.error = Some(format!("Sample Statistics: {e}")),
                }
            }
        }
        self.dock_drag(&ctx);
        // No panel is under the pointer in the Podcast face, so a key cannot act on a Studio panel.
        self.hover = self.hover_next.filter(|_| self.face == settings::Face::Studio);
        if self.layout_dirty && !ctx.input(|i| i.pointer.any_down()) {
            self.save_panels();
        }
        crate::menu_keys::after_draw(&ctx);
        end_escape(&ctx);
        self.frame_timer_end();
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
