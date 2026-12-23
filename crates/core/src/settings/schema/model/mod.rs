//! The [`Settings`] struct, its [`Default`] implementation, and domain accessors.

mod accessors;
mod defaults;
mod presets;

use super::choices::{
    AutoScroll, ExtendSelection, Face, LayoutStyle, MarkerColumns, SpecPalette, SpecWindow, SrcQuality, StartupView, Theme, UiAccent, WaveColour,
};
use crate::appearance::{Colors, Preset};
use crate::chanmap::ChannelMap;
use crate::dither::{DitherType, Shaping};
use crate::freq_axis::FreqAxis;
use crate::snap::SnapSettings;
use crate::statusbar::StatusFields;
use std::path::PathBuf;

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
    /// The amplitude HUD over the waveform is shown (View > Show HUD). On by default.
    pub show_hud: bool,
    /// The amplitude HUD shows only over a selection (its own tick box). On by default.
    pub hud_only_selection: bool,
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
