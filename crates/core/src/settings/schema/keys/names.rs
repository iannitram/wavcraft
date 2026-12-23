//! Settings file key names and environment constants.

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
pub(in crate::settings) const KEY_SHOW_HUD: &str = "show_hud";
pub(in crate::settings) const KEY_HUD_SELECTION: &str = "hud_only_selection";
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
