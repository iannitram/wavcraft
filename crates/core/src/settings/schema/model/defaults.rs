//! Default values for [`Settings`].

use super::super::choices::{
    AutoScroll, ExtendSelection, Face, LayoutStyle, MarkerColumns, SpecPalette, SpecWindow, SrcQuality, StartupView, Theme, UiAccent, WaveColour,
};
use super::super::keys::{
    DEFAULT_BRIGHTNESS, DEFAULT_CONTRAST, DEFAULT_CUT_JOIN_MS, DEFAULT_EDGE_MS, DEFAULT_INTERVAL_SECS, DEFAULT_JKL_STEPS, DEFAULT_KEEP_DAYS,
    DEFAULT_LOUDNESS_TARGET_LUFS, DEFAULT_MARKER_PATTERN, DEFAULT_ROLL_S, DEFAULT_SPEC_DB_RANGE, DEFAULT_SPEC_RESOLUTION, DEFAULT_SPEC_SPLIT_PCT,
    DEFAULT_TRUE_PEAK_DBTP, DEFAULT_ZOOM_FACTOR,
};
use super::Settings;
use crate::appearance::Colors;
use crate::chanmap::ChannelMap;
use crate::dither::{DitherType, Shaping};
use crate::snap::SnapSettings;
use crate::statusbar::StatusFields;

impl Default for Settings {
    /// Default application settings.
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
            show_hud: true,
            hud_only_selection: true,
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
