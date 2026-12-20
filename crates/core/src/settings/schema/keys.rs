//! Settings file keys, environment constants, and preference defaults/limits.

/// The environment variable that sets the session folder (over the settings file).
pub const ENV_SESSION_DIR: &str = "WAVCRAFT_SESSION_DIR";
/// How a person changes the session folder, for messages.
pub const HOW_TO_CHANGE: &str = "File › Session Folder… in WavCraft, or the WAVCRAFT_SESSION_DIR environment variable";

pub(in crate::settings) const KEY_SESSION_FOLDER: &str = "session_folder";
pub(in crate::settings) const KEY_RECORDINGS_FOLDER: &str = "recordings_folder";
/// A session folder path plain text can't hold (see [`crate::settings::cli_kv::needs_hex`]): its native bytes, in hex.
pub(in crate::settings) const KEY_SESSION_FOLDER_HEX: &str = "session_folder_hex";
pub(in crate::settings) const KEY_LANGUAGE: &str = "language";
pub(in crate::settings) const KEY_STATUS_FIELDS: &str = "status_fields";
pub(in crate::settings) const KEY_SPECTRAL_VIEW: &str = "spectral_view";
pub(in crate::settings) const KEY_SNAP: &str = "snap";
pub(in crate::settings) const KEY_SNAP_ZERO: &str = "snap_zero_crossings";
pub(in crate::settings) const KEY_SNAP_COARSE: &str = "snap_ruler_coarse";
pub(in crate::settings) const KEY_SNAP_FINE: &str = "snap_ruler_fine";
pub(in crate::settings) const KEY_SNAP_EDGES: &str = "snap_edges";
pub(in crate::settings) const KEY_SNAP_MARKERS: &str = "snap_markers";
pub(in crate::settings) const KEY_RIGHT_CLICK: &str = "right_click";
/// Preferences > General > Mouse Wheel Zoom: `playhead` zooms at the playhead instead of the pointer.
pub(in crate::settings) const KEY_WHEEL_ZOOM: &str = "wheel_zoom";
pub(in crate::settings) const KEY_HIDDEN_PANELS: &str = "hidden_panels";
pub(in crate::settings) const KEY_DITHER: &str = "dither";
pub(in crate::settings) const KEY_DITHER_TYPE: &str = "dither_type";
pub(in crate::settings) const KEY_DITHER_SHAPING: &str = "dither_shaping";
pub(in crate::settings) const KEY_SYNC_SELECTION: &str = "sync_selection";
pub(in crate::settings) const KEY_SYNC_ZOOM: &str = "sync_zoom";
pub(in crate::settings) const KEY_SYNC_PLAYHEAD: &str = "sync_playhead";
pub(in crate::settings) const KEY_CUT_JOIN: &str = "crossfade_cut_join_ms";
pub(in crate::settings) const KEY_EDGE: &str = "crossfade_edge_ms";
pub(in crate::settings) const KEY_OUTPUT: &str = "output_device";
pub(in crate::settings) const KEY_INPUT: &str = "input_device";
pub(in crate::settings) const KEY_HOST: &str = "audio_host";
pub(in crate::settings) const KEY_BUFFER: &str = "buffer_frames";
pub(in crate::settings) const KEY_OUT_MAP: &str = "output_map";
pub(in crate::settings) const KEY_IN_MAP: &str = "input_map";

pub(in crate::settings) const KEY_SRC_QUALITY: &str = "src_quality";
pub(in crate::settings) const KEY_PLAYBACK_QUALITY: &str = "playback_quality";
pub(in crate::settings) const OLD_KEY_SAVE_MARKERS: &str = "save_markers";
pub(in crate::settings) const OLD_KEY_SAVE_METADATA: &str = "save_metadata";
pub(in crate::settings) const KEY_SAVE_META: &str = "save_include_metadata";
pub(in crate::settings) const KEY_MARKER_PATTERN: &str = "marker_name_pattern";
pub(in crate::settings) const KEY_AUTOSCROLL: &str = "autoscroll";
pub(in crate::settings) const KEY_JKL_STEPS: &str = "jkl_speed_steps";
pub(in crate::settings) const KEY_PREROLL: &str = "preroll_s";
pub(in crate::settings) const KEY_POSTROLL: &str = "postroll_s";
pub(in crate::settings) const KEY_RECORD_OFFSET: &str = "record_offset_ms";
pub(in crate::settings) const KEY_MONITOR_INPUT: &str = "monitor_input";

pub(in crate::settings) const KEY_SPEC_WINDOW: &str = "spec_window";
pub(in crate::settings) const KEY_SPEC_RESOLUTION: &str = "spec_resolution";
pub(in crate::settings) const KEY_SPEC_DB_RANGE: &str = "spec_db_range";
pub(in crate::settings) const KEY_SPEC_SPLIT: &str = "spec_split_pct";
pub(in crate::settings) const KEY_SPEC_PLAY_FREQS: &str = "spec_play_selected_freqs";
pub(in crate::settings) const KEY_LOUDNESS_TARGET: &str = "loudness_target_lufs";
pub(in crate::settings) const KEY_TRUE_PEAK: &str = "true_peak_ceiling_dbtp";
pub(in crate::settings) const KEY_ZOOM_FACTOR: &str = "zoom_factor";
pub(in crate::settings) const KEY_EXTEND_SELECTION: &str = "extend_selection";
pub(in crate::settings) const KEY_CONTEXT_CHANNELS: &str = "context_channel_editing";
pub(in crate::settings) const KEY_THEME: &str = "theme";
/// The value the Charcoal theme and the Workbench layout were saved under before 2026-12-09,
/// when both were called "studio" (renamed so they do not clash with the Studio face).
pub(in crate::settings) const OLD_STUDIO: &str = "studio";
pub(in crate::settings) const KEY_LAYOUT_STYLE: &str = "layout_style";
pub(in crate::settings) const KEY_UI_ACCENT: &str = "ui_accent";
pub(in crate::settings) const KEY_STARTUP_VIEW: &str = "startup_view";
pub(in crate::settings) const KEY_FACE: &str = "face";
pub(in crate::settings) const KEY_WAVE_COLOUR: &str = "waveform_colour";
pub(in crate::settings) const KEY_BRIGHTNESS: &str = "ui_brightness";
pub(in crate::settings) const KEY_LARGE_CONTROLS: &str = "large_controls";
pub(in crate::settings) const KEY_SPEC_PALETTE: &str = "spec_palette";
pub(in crate::settings) const KEY_CONTRAST: &str = "ui_contrast";
/// The settings-file key that holds one appearance preset per line.
pub(in crate::settings) const KEY_PRESET: &str = "appearance_preset";
pub(in crate::settings) const KEY_AUTOSAVE: &str = "autosave_enabled";
pub(in crate::settings) const KEY_SHOW_LEVELS: &str = "show_levels";
pub(in crate::settings) const KEY_INTERVAL: &str = "autosave_interval_secs";
pub(in crate::settings) const KEY_KEEP_DAYS: &str = "autosave_keep_days";
pub(in crate::settings) const KEY_CACHE_MB: &str = "cache_mb";

pub(in crate::settings) const KEY_TIME_DISPLAY: &str = "time_display";
pub(in crate::settings) const KEY_TEMPO: &str = "tempo";
pub(in crate::settings) const KEY_CUSTOM_FPS: &str = "custom_fps";
pub(in crate::settings) const KEY_PANEL_LAYOUT: &str = "panel_layout";
pub(in crate::settings) const KEY_ZONE_SIZES: &str = "zone_sizes";
pub(in crate::settings) const KEY_WORKSPACE: &str = "workspace";
pub(in crate::settings) const KEY_METADATA_FIELDS: &str = "metadata_fields";
pub(in crate::settings) const KEY_MARKER_COLUMNS: &str = "marker_columns";
pub(in crate::settings) const KEY_AMP_SCALE: &str = "amp_scale";
pub(in crate::settings) const KEY_ZOOM_PRESETS: &str = "zoom_presets";
pub(in crate::settings) const KEY_CHANNEL_LAYOUT: &str = "channel_layout";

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

/// The keys a settings file may carry that [`super::Settings::set`] does not take on its own: a list, a
/// switch group, a tempo, the appearance presets. [`super::Settings::validate`] accepts these by name.
pub(in crate::settings) const FILE_ONLY_KEYS: &[&str] = &[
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
