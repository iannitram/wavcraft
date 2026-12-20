//! The [`Settings`] struct, its [`Default`] implementation, and domain accessors.

use super::super::cli_kv;
use super::choices::{
    AutoScroll, ExtendSelection, Face, LayoutStyle, MarkerColumns, SpecPalette, SpecWindow, SrcQuality, StartupView, Theme, UiAccent, WaveColour,
};
use super::keys::{
    DEFAULT_BRIGHTNESS, DEFAULT_CONTRAST, DEFAULT_CUT_JOIN_MS, DEFAULT_EDGE_MS, DEFAULT_INTERVAL_SECS, DEFAULT_JKL_STEPS, DEFAULT_KEEP_DAYS,
    DEFAULT_LOUDNESS_TARGET_LUFS, DEFAULT_MARKER_PATTERN, DEFAULT_ROLL_S, DEFAULT_SPEC_DB_RANGE, DEFAULT_SPEC_RESOLUTION, DEFAULT_SPEC_SPLIT_PCT,
    DEFAULT_TRUE_PEAK_DBTP, DEFAULT_ZOOM_FACTOR,
};
use crate::appearance::{self, Colors, Preset};
use crate::chanmap::ChannelMap;
use crate::dither::{DitherType, Shaping};
use crate::freq_axis::FreqAxis;
use crate::snap::SnapSettings;
use crate::statusbar::StatusFields;
use std::path::{Path, PathBuf};
use std::time::Duration;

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

    pub(in crate::settings) fn store_preset(&mut self, p: Preset) {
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
