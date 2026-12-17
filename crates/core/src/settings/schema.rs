//! Settings keys, defaults, choice enums, the [`Settings`] struct, and domain accessors.

use super::cli_kv;
use crate::appearance::{self, Colors, Preset};
use crate::chanmap::ChannelMap;
use crate::dither::{DitherType, Shaping};
use crate::freq_axis::FreqAxis;
use crate::snap::SnapSettings;
use crate::statusbar::StatusFields;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The environment variable that sets the session folder (over the settings file).
pub const ENV_SESSION_DIR: &str = "WAVCRAFT_SESSION_DIR";
/// How a person changes the session folder, for messages.
pub const HOW_TO_CHANGE: &str = "File › Session Folder… in WavCraft, or the WAVCRAFT_SESSION_DIR environment variable";

pub(super) const KEY_SESSION_FOLDER: &str = "session_folder";
pub(super) const KEY_RECORDINGS_FOLDER: &str = "recordings_folder";
/// A session folder path plain text can't hold (see [`cli_kv::needs_hex`]): its native bytes, in hex.
pub(super) const KEY_SESSION_FOLDER_HEX: &str = "session_folder_hex";
pub(super) const KEY_LANGUAGE: &str = "language";
pub(super) const KEY_STATUS_FIELDS: &str = "status_fields";
pub(super) const KEY_SPECTRAL_VIEW: &str = "spectral_view";
pub(super) const KEY_SNAP: &str = "snap";
pub(super) const KEY_SNAP_ZERO: &str = "snap_zero_crossings";
pub(super) const KEY_SNAP_COARSE: &str = "snap_ruler_coarse";
pub(super) const KEY_SNAP_FINE: &str = "snap_ruler_fine";
pub(super) const KEY_SNAP_EDGES: &str = "snap_edges";
pub(super) const KEY_SNAP_MARKERS: &str = "snap_markers";
pub(super) const KEY_RIGHT_CLICK: &str = "right_click";
/// Preferences > General > Mouse Wheel Zoom: `playhead` zooms at the playhead instead of the pointer.
pub(super) const KEY_WHEEL_ZOOM: &str = "wheel_zoom";
pub(super) const KEY_HIDDEN_PANELS: &str = "hidden_panels";
pub(super) const KEY_DITHER: &str = "dither";
pub(super) const KEY_DITHER_TYPE: &str = "dither_type";
pub(super) const KEY_DITHER_SHAPING: &str = "dither_shaping";
pub(super) const KEY_SYNC_SELECTION: &str = "sync_selection";
pub(super) const KEY_SYNC_ZOOM: &str = "sync_zoom";
pub(super) const KEY_SYNC_PLAYHEAD: &str = "sync_playhead";
pub(super) const KEY_CUT_JOIN: &str = "crossfade_cut_join_ms";
pub(super) const KEY_EDGE: &str = "crossfade_edge_ms";
pub(super) const KEY_OUTPUT: &str = "output_device";
pub(super) const KEY_INPUT: &str = "input_device";
pub(super) const KEY_HOST: &str = "audio_host";
pub(super) const KEY_BUFFER: &str = "buffer_frames";
pub(super) const KEY_OUT_MAP: &str = "output_map";
pub(super) const KEY_IN_MAP: &str = "input_map";

pub(super) const KEY_SRC_QUALITY: &str = "src_quality";
pub(super) const KEY_PLAYBACK_QUALITY: &str = "playback_quality";
pub(super) const OLD_KEY_SAVE_MARKERS: &str = "save_markers";
pub(super) const OLD_KEY_SAVE_METADATA: &str = "save_metadata";
pub(super) const KEY_SAVE_META: &str = "save_include_metadata";
pub(super) const KEY_MARKER_PATTERN: &str = "marker_name_pattern";
pub(super) const KEY_AUTOSCROLL: &str = "autoscroll";
pub(super) const KEY_JKL_STEPS: &str = "jkl_speed_steps";
pub(super) const KEY_PREROLL: &str = "preroll_s";
pub(super) const KEY_POSTROLL: &str = "postroll_s";
pub(super) const KEY_RECORD_OFFSET: &str = "record_offset_ms";
pub(super) const KEY_MONITOR_INPUT: &str = "monitor_input";

pub(super) const KEY_SPEC_WINDOW: &str = "spec_window";
pub(super) const KEY_SPEC_RESOLUTION: &str = "spec_resolution";
pub(super) const KEY_SPEC_DB_RANGE: &str = "spec_db_range";
pub(super) const KEY_SPEC_SPLIT: &str = "spec_split_pct";
pub(super) const KEY_SPEC_PLAY_FREQS: &str = "spec_play_selected_freqs";
pub(super) const KEY_LOUDNESS_TARGET: &str = "loudness_target_lufs";
pub(super) const KEY_TRUE_PEAK: &str = "true_peak_ceiling_dbtp";
pub(super) const KEY_ZOOM_FACTOR: &str = "zoom_factor";
pub(super) const KEY_EXTEND_SELECTION: &str = "extend_selection";
pub(super) const KEY_CONTEXT_CHANNELS: &str = "context_channel_editing";
pub(super) const KEY_THEME: &str = "theme";
/// The value the Charcoal theme and the Workbench layout were saved under before 2026-12-09,
/// when both were called "studio" (renamed so they do not clash with the Studio face).
pub(super) const OLD_STUDIO: &str = "studio";
pub(super) const KEY_LAYOUT_STYLE: &str = "layout_style";
pub(super) const KEY_UI_ACCENT: &str = "ui_accent";
pub(super) const KEY_STARTUP_VIEW: &str = "startup_view";
pub(super) const KEY_FACE: &str = "face";
pub(super) const KEY_WAVE_COLOUR: &str = "waveform_colour";
pub(super) const KEY_BRIGHTNESS: &str = "ui_brightness";
pub(super) const KEY_LARGE_CONTROLS: &str = "large_controls";
pub(super) const KEY_SPEC_PALETTE: &str = "spec_palette";
pub(super) const KEY_CONTRAST: &str = "ui_contrast";
/// The settings-file key that holds one appearance preset per line.
pub(super) const KEY_PRESET: &str = "appearance_preset";
pub(super) const KEY_AUTOSAVE: &str = "autosave_enabled";
pub(super) const KEY_SHOW_LEVELS: &str = "show_levels";
pub(super) const KEY_INTERVAL: &str = "autosave_interval_secs";
pub(super) const KEY_KEEP_DAYS: &str = "autosave_keep_days";
pub(super) const KEY_CACHE_MB: &str = "cache_mb";

pub(super) const KEY_TIME_DISPLAY: &str = "time_display";
pub(super) const KEY_TEMPO: &str = "tempo";
pub(super) const KEY_CUSTOM_FPS: &str = "custom_fps";
pub(super) const KEY_PANEL_LAYOUT: &str = "panel_layout";
pub(super) const KEY_ZONE_SIZES: &str = "zone_sizes";
pub(super) const KEY_WORKSPACE: &str = "workspace";
pub(super) const KEY_METADATA_FIELDS: &str = "metadata_fields";
pub(super) const KEY_MARKER_COLUMNS: &str = "marker_columns";
pub(super) const KEY_AMP_SCALE: &str = "amp_scale";
pub(super) const KEY_ZOOM_PRESETS: &str = "zoom_presets";
pub(super) const KEY_CHANNEL_LAYOUT: &str = "channel_layout";

/// The journal is written at most this often by default (seconds).
pub const DEFAULT_INTERVAL_SECS: u64 = 2;
/// Allowed journal intervals, seconds.
pub const INTERVAL_RANGE: std::ops::RangeInclusive<u64> = 1..=3600;
/// The default age, in days, at which "Clean up old sessions" may remove a session.
pub const DEFAULT_KEEP_DAYS: u32 = 30;
/// Allowed values for the keep-days setting.
pub const KEEP_DAYS_RANGE: std::ops::RangeInclusive<u32> = 1..=3650;
/// Allowed block cache budgets, megabytes.
pub const CACHE_MB_RANGE: std::ops::RangeInclusive<u64> = 64..=65_536;

/// Every preference key, in the order the file lists them (`hidden_panels` belongs to the Window
/// menu and is not one of them; `show_levels`, also a Window-menu switch, is kept here).
pub const KEYS: [&str; 51] = [
    KEY_SESSION_FOLDER,
    KEY_CUT_JOIN,
    KEY_EDGE,
    KEY_OUTPUT,
    KEY_INPUT,
    KEY_RECORDINGS_FOLDER,
    KEY_SRC_QUALITY,
    KEY_SAVE_META,
    KEY_MARKER_PATTERN,
    KEY_AUTOSCROLL,
    KEY_JKL_STEPS,
    KEY_PREROLL,
    KEY_POSTROLL,
    KEY_RECORD_OFFSET,
    KEY_MONITOR_INPUT,
    KEY_SPEC_WINDOW,
    KEY_SPEC_RESOLUTION,
    KEY_SPEC_DB_RANGE,
    KEY_SPEC_SPLIT,
    KEY_SPEC_PLAY_FREQS,
    KEY_TIME_DISPLAY,
    KEY_LOUDNESS_TARGET,
    KEY_TRUE_PEAK,
    KEY_ZOOM_FACTOR,
    KEY_EXTEND_SELECTION,
    KEY_CONTEXT_CHANNELS,
    KEY_THEME,
    KEY_LAYOUT_STYLE,
    KEY_UI_ACCENT,
    KEY_STARTUP_VIEW,
    KEY_FACE,
    KEY_WAVE_COLOUR,
    KEY_BRIGHTNESS,
    "color.waveform",
    "color.selection",
    "color.cursor",
    "color.playhead",
    "color.background",
    KEY_SPEC_PALETTE,
    KEY_CONTRAST,
    KEY_AUTOSAVE,
    KEY_INTERVAL,
    KEY_KEEP_DAYS,
    KEY_CACHE_MB,
    KEY_PLAYBACK_QUALITY,
    KEY_HOST,
    KEY_BUFFER,
    KEY_OUT_MAP,
    KEY_IN_MAP,
    KEY_LARGE_CONTROLS,
    KEY_SHOW_LEVELS,
];

/// The keys a settings file may carry that [`Settings::set`] does not take on its own: a list, a
/// switch group, a tempo, the appearance presets. [`Settings::validate`] accepts these by name.
pub(super) const FILE_ONLY_KEYS: &[&str] = &[
    KEY_LANGUAGE,
    KEY_DITHER,
    KEY_DITHER_TYPE,
    KEY_DITHER_SHAPING,
    KEY_RIGHT_CLICK,
    KEY_WHEEL_ZOOM,
    KEY_CUSTOM_FPS,
    KEY_AMP_SCALE,
    KEY_CHANNEL_LAYOUT,
    KEY_STATUS_FIELDS,
    KEY_SPECTRAL_VIEW,
    KEY_SNAP,
    KEY_SNAP_ZERO,
    KEY_SNAP_COARSE,
    KEY_SNAP_FINE,
    KEY_SNAP_EDGES,
    KEY_SNAP_MARKERS,
    KEY_HIDDEN_PANELS,
    KEY_SESSION_FOLDER_HEX,
    KEY_SYNC_SELECTION,
    KEY_SYNC_ZOOM,
    KEY_SYNC_PLAYHEAD,
    KEY_PANEL_LAYOUT,
    KEY_ZONE_SIZES,
    KEY_WORKSPACE,
    KEY_METADATA_FIELDS,
    KEY_MARKER_COLUMNS,
    KEY_ZOOM_PRESETS,
    KEY_TEMPO,
    KEY_PRESET,
];

/// Spectral display resolutions (FFT lengths in frames) the page offers, and the default.
pub const SPEC_RESOLUTIONS: [u32; 6] = [256, 512, 1024, 2048, 4096, 8192];
pub const DEFAULT_SPEC_RESOLUTION: u32 = 2048;
/// The spectral display's dB range (top is 0 dBFS): whole dB, limits and default.
pub const MIN_SPEC_DB_RANGE: u32 = 40;
pub const MAX_SPEC_DB_RANGE: u32 = 160;
pub const DEFAULT_SPEC_DB_RANGE: u32 = 100;
/// The spectral display's share of the height the waveform keeps when both show, in percent: limits and default.
pub const MIN_SPEC_SPLIT_PCT: u32 = 10;
pub const MAX_SPEC_SPLIT_PCT: u32 = 90;
pub const DEFAULT_SPEC_SPLIT_PCT: u32 = 50;
/// Default loudness target (LUFS) and true-peak ceiling (dBTP), and their limits.
pub const DEFAULT_LOUDNESS_TARGET_LUFS: f32 = -16.0;
pub const MIN_LOUDNESS_TARGET_LUFS: f32 = -70.0;
pub const MAX_LOUDNESS_TARGET_LUFS: f32 = 0.0;
pub const DEFAULT_TRUE_PEAK_DBTP: f32 = -1.0;
pub const MIN_TRUE_PEAK_DBTP: f32 = -20.0;
pub const MAX_TRUE_PEAK_DBTP: f32 = 0.0;
/// Zoom In/Out multiplies the view by this much: limits and default.
pub const MIN_ZOOM_FACTOR: f32 = 1.1;
pub const MAX_ZOOM_FACTOR: f32 = 8.0;
pub const DEFAULT_ZOOM_FACTOR: f32 = 2.0;
/// Interface brightness (1 is the theme as drawn): limits and default.
pub const MIN_BRIGHTNESS: f32 = 0.5;
pub const MAX_BRIGHTNESS: f32 = 1.5;
pub const DEFAULT_BRIGHTNESS: f32 = 1.0;
/// Interface contrast (1 is the theme as drawn): limits and default.
pub const MIN_CONTRAST: f32 = 0.5;
pub const MAX_CONTRAST: f32 = 1.5;
pub const DEFAULT_CONTRAST: f32 = 1.0;

/// A preference that is one of a few named choices: `ALL`, `name`, `from_name`, `NAMES`.
macro_rules! choice {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $v:ident = $text:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name { $($(#[$vm])* $v),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),+];
            /// The choices as the settings file and `PREF` spell them, for messages.
            pub const NAMES: &'static str = concat!($($text, ", "),+);

            pub fn name(self) -> &'static str {
                match self { $($name::$v => $text),+ }
            }

            pub fn from_name(s: &str) -> Option<$name> {
                $name::ALL.iter().copied().find(|c| c.name() == s)
            }
        }
    };
}

choice! {
    /// The window function of the spectral display's FFT.
    SpecWindow {
        Hann = "hann",
        Hamming = "hamming",
        Blackman = "blackman",
        BlackmanHarris = "blackman-harris",
        Rectangular = "rectangular",
    }
}

choice! {
    /// Which edge Shift-click moves when it extends a selection.
    ExtendSelection {
        /// The edge nearest the click.
        Nearest = "nearest",
        /// The edge away from the anchor, so the anchor never moves.
        Anchor = "anchor",
    }
}

choice! {
    /// The interface theme.
    Theme {
        /// Follow the operating system (dark when it can't say).
        System = "system",
        Light = "light",
        Dark = "dark",
        /// Modern dark charcoal chrome with deep canvas and emerald waveform.
        Charcoal = "charcoal",
        /// Retro neutral-gray desktop chrome with pure black canvas and phosphor green waveform.
        Classic = "classic",
    }
}

choice! {
    /// Overall window panel arrangement.
    LayoutStyle {
        /// Three-zone dock layout (left, right, bottom).
        Standard = "standard",
        /// Two-pane workbench layout: left column, full-width Editor/Mixer, integrated
        /// transport/timecode/zoom strip, and side-by-side Levels + Selection/View bottom strip.
        Workbench = "workbench",
    }
}

choice! {
    /// Accent colour for active tabs, toolbar buttons, playhead cap, and highlights.
    UiAccent {
        Blue = "blue",
        Green = "green",
    }
}

choice! {
    /// Which editor view opens when launched without a file argument.
    StartupView {
        Waveform = "waveform",
        Multitrack = "multitrack",
    }
}

choice! {
    /// The interface's face: the studio or the podcast.
    Face {
        /// The studio's look (the default).
        Studio = "studio",
        Podcast = "podcast",
    }
}

choice! {
    /// The spectrogram's colour ramp (quiet to loud); the stops are in [`appearance`].
    SpecPalette {
        /// Black through violet and orange to pale yellow.
        Ember = "ember",
        /// Black through deep blue and teal to ice white.
        Glacier = "glacier",
        /// Black to white.
        Mono = "mono",
        /// Black through dark green to pale lime.
        Forest = "forest",
        /// Navy through plum and rose to cream.
        Dusk = "dusk",
    }
}

choice! {
    /// The waveform colour, from a small palette.
    WaveColour {
        Green = "green",
        Blue = "blue",
        Amber = "amber",
        Rose = "rose",
        Cyan = "cyan",
        White = "white",
    }
}

impl WaveColour {
    /// The colour as red, green, blue.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            WaveColour::Green => [64, 200, 140],
            WaveColour::Blue => [90, 150, 240],
            WaveColour::Amber => [235, 170, 60],
            WaveColour::Rose => [230, 100, 140],
            WaveColour::Cyan => [70, 200, 215],
            WaveColour::White => [235, 235, 235],
        }
    }
}

/// The default marker name pattern (`{n}` is the marker's number).
pub const DEFAULT_MARKER_PATTERN: &str = "Marker {n}";
/// The longest marker name pattern accepted, in characters.
pub const MAX_MARKER_PATTERN_CHARS: usize = 64;
/// Playback speeds the J/K/L keys step through, by default.
pub const DEFAULT_JKL_STEPS: [f32; 4] = [0.5, 1.0, 2.0, 4.0];
/// The most speeds, and the slowest and fastest speed, the JKL list accepts.
pub const MAX_JKL_STEPS: usize = 8;
pub const MIN_JKL_SPEED: f32 = 0.05;
pub const MAX_JKL_SPEED: f32 = 16.0;
/// Pre-roll and post-roll defaults and ceiling, in seconds.
pub const DEFAULT_ROLL_S: f32 = 2.0;
pub const MAX_ROLL_S: f32 = 60.0;
/// The record offset (latency compensation) is within plus or minus this many ms.
pub const MAX_RECORD_OFFSET_MS: i32 = 1000;

/// Sample rate conversion quality (the default for conversions that don't ask for one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SrcQuality {
    Low,
    Medium,
    High,
    Best,
}

impl SrcQuality {
    pub const ALL: [SrcQuality; 4] = [SrcQuality::Low, SrcQuality::Medium, SrcQuality::High, SrcQuality::Best];

    pub fn name(self) -> &'static str {
        match self {
            SrcQuality::Low => "low",
            SrcQuality::Medium => "medium",
            SrcQuality::High => "high",
            SrcQuality::Best => "best",
        }
    }

    pub fn from_name(s: &str) -> Option<SrcQuality> {
        SrcQuality::ALL.into_iter().find(|q| q.name() == s)
    }
}

/// How the view follows the playhead while playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoScroll {
    /// Jump a page when the playhead reaches the edge.
    Pagewise,
    /// Keep the playhead in the middle.
    Centred,
    Off,
}

impl AutoScroll {
    pub const ALL: [AutoScroll; 3] = [AutoScroll::Pagewise, AutoScroll::Centred, AutoScroll::Off];

    pub fn name(self) -> &'static str {
        match self {
            AutoScroll::Pagewise => "pagewise",
            AutoScroll::Centred => "centred",
            AutoScroll::Off => "off",
        }
    }

    pub fn from_name(s: &str) -> Option<AutoScroll> {
        AutoScroll::ALL.into_iter().find(|a| a.name() == s)
    }
}

/// What the buffer size preference shows (and accepts) for "the device's own default".
pub const DEVICE_DEFAULT: &str = "Device default";
/// The largest buffer size (frames) the preference accepts.
pub const MAX_BUFFER_FRAMES: u32 = 65_536;

/// What a device preference shows (and accepts) for "no device chosen: use the system's".
pub const SYSTEM_DEFAULT: &str = "System default";

/// The edit crossfade defaults, in milliseconds (Audition's Preferences > Data).
pub const DEFAULT_CUT_JOIN_MS: u32 = 2;
pub const DEFAULT_EDGE_MS: u32 = 5;
/// The longest crossfade the preferences accept.
pub const MAX_CROSSFADE_MS: u32 = 1000;

/// Which columns the Markers panel shows besides the name (A181).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkerColumns {
    pub start: bool,
    pub end: bool,
    pub duration: bool,
    pub kind: bool,
    pub description: bool,
}

impl MarkerColumns {
    /// The columns' settings names, in display order.
    pub const NAMES: [&'static str; 5] = ["start", "end", "duration", "type", "description"];

    pub fn get(&self, i: usize) -> bool {
        [self.start, self.end, self.duration, self.kind, self.description].get(i).copied().unwrap_or(false)
    }

    pub fn set(&mut self, i: usize, on: bool) {
        match i {
            0 => self.start = on,
            1 => self.end = on,
            2 => self.duration = on,
            3 => self.kind = on,
            4 => self.description = on,
            _ => {}
        }
    }

    /// `start,end,duration,type` style list of the columns that are on.
    pub fn to_list(&self) -> String {
        (0..Self::NAMES.len()).filter(|&i| self.get(i)).map(|i| Self::NAMES[i]).collect::<Vec<_>>().join(",")
    }

    /// The columns named in `list` (unknown names are ignored).
    pub fn from_list(list: &str) -> MarkerColumns {
        let mut c = MarkerColumns { start: false, end: false, duration: false, kind: false, description: false };
        for name in list.split(',').map(str::trim) {
            if let Some(i) = Self::NAMES.iter().position(|n| *n == name) {
                c.set(i, true);
            }
        }
        c
    }
}

impl Default for MarkerColumns {
    fn default() -> Self {
        MarkerColumns { start: true, end: true, duration: true, kind: true, description: false }
    }
}

/// What the settings file holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Where session stores go (`None`: the default).
    pub session_folder: Option<PathBuf>,
    /// Where recordings go (`None`: the default).
    pub recordings_folder: Option<PathBuf>,
    /// The interface language's code (`None`: English). Written only when set, so a file without
    /// it keeps its old format.
    pub language: Option<String>,
    /// Right-click in the waveform opens a context menu instead of moving the nearest selection
    /// edge to the click (Audition's preference; off is its default).
    pub right_click_menu: bool,
    /// The mouse wheel zooms time at the playhead rather than at the pointer (Audition's Preferences >
    /// General > Mouse Wheel Zoom; off, the pointer, is its default). Ctrl over the time ruler
    /// zooms at the other one.
    pub wheel_zoom_playhead: bool,
    /// Ids of the panels the person hid (`crate::panels`); a panel not listed is shown.
    pub hidden_panels: Vec<String>,
    /// Dither when a save reduces bit depth (item A4; off by default, as in Audition). Kept as
    /// `dither = on`, written only when on, last in the file.
    pub dither: bool,
    /// The dither type the Convert Sample Type dialog remembers: triangular (the default) or
    /// rectangular. Written only when it is not triangular. Used while `dither` is on.
    pub dither_type: DitherType,
    /// The noise shaping the Convert Sample Type dialog remembers (none, the default, light or
    /// strong). Written only when it is not none.
    pub dither_shaping: Shaping,
    /// Crossfade where Delete or Cut closes a gap, in ms (0: none).
    pub cut_join_ms: u32,
    /// Crossfade at every other edit boundary, in ms (0: none).
    pub edge_ms: u32,
    /// The output device's name (`None`: the system default).
    pub output_device: Option<String>,
    /// Preferred recording input by device name (`None`: the system default).
    pub input_device: Option<String>,
    /// View › Time Display.
    pub time_display: crate::view::TimeFormat,
    /// What follows the owner when switching between open documents (View menu).
    pub sync: crate::view::SyncOptions,
    /// Tempo and time signature per document, keyed by the document's path (Bars and Beats, A101).
    pub tempos: std::collections::BTreeMap<String, crate::tempo::Tempo>,
    /// Where the panels are docked, as `crate::panels::Layout::encode` writes it (empty: default).
    pub panel_layout: String,
    /// The dock zones' sizes, as `Layout::encode` writes them (empty: default).
    pub zone_sizes: String,
    /// The workspace in use (`crate::workspaces`; empty: Default).
    pub workspace: String,
    /// Ids of the metadata fields file-listing panels show (`crate::panels::MetadataField`);
    /// `None`: never chosen, use the defaults.
    pub metadata_fields: Option<Vec<String>>,
    /// Default sample rate conversion quality.
    pub src_quality: SrcQuality,
    /// Sample-rate conversion quality for playback when the file's rate differs from the device's (`playback_quality = fast|high`).
    pub playback_quality: crate::resample::Quality,
    /// "Include markers and other metadata" when saving (A262): the default for each opened file.
    /// Off drops the markers and the INFO/BWF metadata, like Audition; only `fmt ` and `data` remain.
    pub save_include_metadata: bool,
    /// The name a new marker gets (`{n}`: its number).
    pub marker_name_pattern: String,
    /// How the view follows the playhead.
    pub autoscroll: AutoScroll,
    /// The speeds J/K/L step through, ascending, as a multiple of normal speed.
    pub jkl_steps: Vec<f32>,
    /// Pre-roll and post-roll in seconds.
    pub preroll_s: f32,
    pub postroll_s: f32,
    /// Record offset in ms (positive: later). Stored only; recording applies it when it exists.
    pub record_offset_ms: i32,
    /// Hear the input through the output while recording (C025). Off by default.
    pub monitor_input: bool,
    /// Spectral Displays page: window function, FFT length, dB range (top is 0 dBFS).
    pub spec_window: SpecWindow,
    pub spec_resolution: u32,
    pub spec_db_range: u32,
    /// The share of the height the waveform keeps when the spectral display shows too, in percent (the divider).
    pub spec_split_pct: u32,
    /// Placeholder: play only the selected frequencies. Stored only.
    pub spec_play_selected_freqs: bool,
    /// Loudness and Diagnostics page: the default target (LUFS) and true-peak ceiling (dBTP).
    pub loudness_target_lufs: f32,
    pub true_peak_ceiling_dbtp: f32,
    /// General page: how much Zoom In/Out changes the view; the extend-selection rule; whether
    /// an edit follows the channel the pointer is over.
    pub zoom_factor: f32,
    pub extend_selection: ExtendSelection,
    pub context_channel_editing: bool,
    /// Appearance page.
    pub theme: Theme,
    pub layout_style: LayoutStyle,
    pub ui_accent: UiAccent,
    pub startup_view: StartupView,
    /// The interface's face, studio or podcast (M1).
    pub face: Face,
    pub waveform_colour: WaveColour,
    pub ui_brightness: f32,
    /// Large controls (M4): every button and handle grab at least 44 px, for touch. Off by default.
    pub large_controls: bool,
    /// The Levels strip along the bottom is shown (Window > Levels). On by default.
    pub show_levels: bool,
    /// Colour overrides (`color.<item>`), the spectrogram palette, contrast, and the named presets.
    pub colors: Colors,
    pub spec_palette: SpecPalette,
    pub ui_contrast: f32,
    pub presets: Vec<Preset>,
    /// Auto Save writes a journal while the document has unsaved work.
    pub autosave_enabled: bool,
    /// The most often a journal is written, in seconds.
    pub autosave_interval_secs: u64,
    /// "Clean up old sessions" removes a session only when it is older than this many days.
    pub autosave_keep_days: u32,
    /// The block cache's RAM budget in megabytes (`None`: the default).
    pub cache_mb: Option<u64>,
    /// The Markers panel's columns.
    pub marker_columns: MarkerColumns,
    /// The frame rate of the custom time format, 2 to 1000 (A102).
    pub custom_fps: u16,
    /// The audio host (driver API) by name: CoreAudio, WASAPI, ALSA… (`None`: the system's default).
    pub audio_host: Option<String>,
    /// The output buffer size in frames, applied when the stream reopens (`None`: the device's).
    pub buffer_frames: Option<u32>,
    /// Document channel → device output channel (empty: the automatic layout).
    pub output_map: ChannelMap,
    /// Device input channel → record channel (empty: the automatic layout). Kept for recording.
    pub input_map: ChannelMap,
    /// Which things snapping pulls to, and whether it is on (f49; it lasts from run to run).
    pub snap: SnapSettings,
    /// How the amplitude ruler labels its scale.
    pub amp_scale: crate::view::AmpScale,
    /// The five Zoom to Time slots, in seconds (f69).
    pub zoom_presets: crate::view::ZoomPresets,
    /// Whether the waveform shows channels layered in one lane or stacked in lanes.
    pub channel_layout: crate::channels::ChannelLayout,
    /// Which fields the status bar shows (`status_fields = name,format,…`).
    pub status_fields: StatusFields,
    /// The spectral display's frequency band and scale (`spectral_view = <lo_hz> <hi_hz> lin|log_partial|log`);
    /// `None`: the whole range on the logarithmic scale.
    pub spectral_view: Option<FreqAxis>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            session_folder: None,
            recordings_folder: None,
            language: None,
            right_click_menu: true,
            wheel_zoom_playhead: false,
            hidden_panels: Vec::new(),
            dither: false,
            dither_type: DitherType::Triangular,
            dither_shaping: Shaping::None,
            cut_join_ms: DEFAULT_CUT_JOIN_MS,
            edge_ms: DEFAULT_EDGE_MS,
            output_device: None,
            input_device: None,
            time_display: crate::view::TimeFormat::default(),
            sync: crate::view::SyncOptions::default(),
            tempos: std::collections::BTreeMap::new(),
            panel_layout: String::new(),
            zone_sizes: String::new(),
            workspace: String::new(),
            metadata_fields: None,
            src_quality: SrcQuality::High,
            playback_quality: crate::resample::Quality::default(),
            save_include_metadata: true,
            marker_name_pattern: DEFAULT_MARKER_PATTERN.to_string(),
            autoscroll: AutoScroll::Pagewise,
            jkl_steps: DEFAULT_JKL_STEPS.to_vec(),
            preroll_s: DEFAULT_ROLL_S,
            postroll_s: DEFAULT_ROLL_S,
            record_offset_ms: 0,
            monitor_input: false,
            spec_window: SpecWindow::Hann,
            spec_resolution: DEFAULT_SPEC_RESOLUTION,
            spec_db_range: DEFAULT_SPEC_DB_RANGE,
            spec_split_pct: DEFAULT_SPEC_SPLIT_PCT,
            spec_play_selected_freqs: false,
            loudness_target_lufs: DEFAULT_LOUDNESS_TARGET_LUFS,
            true_peak_ceiling_dbtp: DEFAULT_TRUE_PEAK_DBTP,
            zoom_factor: DEFAULT_ZOOM_FACTOR,
            extend_selection: ExtendSelection::Nearest,
            context_channel_editing: false,
            theme: Theme::Dark,
            layout_style: LayoutStyle::Standard,
            ui_accent: UiAccent::Blue,
            startup_view: StartupView::Waveform,
            face: Face::Studio,
            waveform_colour: WaveColour::Green,
            ui_brightness: DEFAULT_BRIGHTNESS,
            large_controls: false,
            show_levels: true,
            colors: Colors::default(),
            spec_palette: SpecPalette::Ember,
            ui_contrast: DEFAULT_CONTRAST,
            presets: Vec::new(),
            autosave_enabled: true,
            autosave_interval_secs: DEFAULT_INTERVAL_SECS,
            autosave_keep_days: DEFAULT_KEEP_DAYS,
            cache_mb: None,
            marker_columns: MarkerColumns::default(),
            custom_fps: crate::smpte::CUSTOM_DEFAULT_FPS,
            audio_host: None,
            buffer_frames: None,
            output_map: ChannelMap::default(),
            input_map: ChannelMap::default(),
            snap: SnapSettings::default(),
            amp_scale: crate::view::AmpScale::default(),
            zoom_presets: crate::view::ZoomPresets::default(),
            channel_layout: crate::channels::ChannelLayout::default(),
            status_fields: StatusFields::default(),
            spectral_view: None,
        }
    }
}

impl Settings {
    /// The block cache budget in bytes: the setting, else the default.
    pub fn cache_bytes(&self) -> u64 {
        self.cache_mb.map_or_else(crate::store::default_cache_bytes, |mb| mb << 20)
    }

    /// The crossfade lengths as durations: `(cut_join, edge)`.
    pub fn crossfades(&self) -> (Duration, Duration) {
        (Duration::from_millis(u64::from(self.cut_join_ms)), Duration::from_millis(u64::from(self.edge_ms)))
    }

    /// The tempo kept for the document at `path` (the default, 120 bpm in 4/4, when none).
    pub fn tempo_for(&self, path: &Path) -> crate::tempo::Tempo {
        self.tempos.get(path.to_string_lossy().as_ref()).copied().unwrap_or_default()
    }

    /// Keep `tempo` for the document at `path`.
    pub fn set_tempo_for(&mut self, path: &Path, tempo: crate::tempo::Tempo) {
        self.tempos.insert(path.to_string_lossy().into_owned(), tempo);
    }

    /// The JKL playback speeds, ascending (1 to 8 of them).
    pub fn jkl_speed_steps(&self) -> &[f32] {
        &self.jkl_steps
    }

    /// Pre-roll: play this long before the cursor when previewing an edit point.
    pub fn preroll(&self) -> Duration {
        Duration::from_secs_f32(self.preroll_s)
    }

    /// Post-roll: play this long after the selection's end when previewing.
    pub fn postroll(&self) -> Duration {
        Duration::from_secs_f32(self.postroll_s)
    }

    /// The spectral display's FFT length, window function and lowest level (dBFS) from the
    /// preferences, put into `params`.
    pub fn apply_to_spectrogram(&self, params: &mut crate::SpectrogramParams) {
        params.fft_size = self.spec_resolution as usize;
        params.window = self.spec_window;
        params.floor_db = -(self.spec_db_range as f32);
        params.ceil_db = 0.0;
    }

    /// Default loudness target in LUFS (-16 unless changed).
    pub fn loudness_target(&self) -> f32 {
        self.loudness_target_lufs
    }

    /// Default true-peak ceiling in dBTP (-1 unless changed).
    pub fn true_peak_ceiling(&self) -> f32 {
        self.true_peak_ceiling_dbtp
    }

    /// The waveform colour as red, green, blue. Under `Classic` or `Charcoal` with the default
    /// `Green` wave choice, returns that theme's characteristic phosphor/emerald green.
    pub fn waveform_rgb(&self) -> [u8; 3] {
        match (self.theme, self.waveform_colour) {
            (Theme::Classic, WaveColour::Green) => [0, 240, 72],
            (Theme::Charcoal, WaveColour::Green) => [56, 224, 144],
            (_, c) => c.rgb(),
        }
    }

    /// The name for marker number `n` from the pattern (`{n}` replaced; a pattern without it
    /// gets the number appended).
    pub fn marker_name(&self, n: u32) -> String {
        cli_kv::marker_name(&self.marker_name_pattern, n)
    }

    pub(super) fn store_preset(&mut self, p: Preset) {
        match self.presets.iter_mut().find(|q| q.name == p.name) {
            Some(q) => *q = p,
            None => {
                if self.presets.len() < appearance::MAX_PRESETS {
                    self.presets.push(p);
                }
            }
        }
    }

    /// The saved appearance presets' names, in the order saved.
    pub fn preset_names(&self) -> Vec<String> {
        self.presets.iter().map(|p| p.name.clone()).collect()
    }

    /// Save the current colours, palette, brightness and contrast as preset `name` (replacing one of that name).
    pub fn save_preset(&mut self, name: &str) -> Result<(), String> {
        let name = appearance::check_name(name)?;
        if self.presets.len() >= appearance::MAX_PRESETS && !self.presets.iter().any(|p| p.name == name) {
            return Err(format!("at most {} presets; delete one first", appearance::MAX_PRESETS));
        }
        let p = Preset { name, colors: self.colors, spec_palette: self.spec_palette, brightness: self.ui_brightness, contrast: self.ui_contrast };
        self.store_preset(p);
        Ok(())
    }

    /// Make preset `name` the current appearance.
    pub fn load_preset(&mut self, name: &str) -> Result<(), String> {
        let p = self.presets.iter().find(|p| p.name == name.trim()).ok_or_else(|| format!("no preset named {:?}", name.trim()))?.clone();
        self.colors = p.colors;
        self.spec_palette = p.spec_palette;
        self.ui_brightness = p.brightness;
        self.ui_contrast = p.contrast;
        Ok(())
    }

    /// Delete preset `name`.
    pub fn delete_preset(&mut self, name: &str) -> Result<(), String> {
        let at = self.presets.iter().position(|p| p.name == name.trim()).ok_or_else(|| format!("no preset named {:?}", name.trim()))?;
        self.presets.remove(at);
        Ok(())
    }
}
