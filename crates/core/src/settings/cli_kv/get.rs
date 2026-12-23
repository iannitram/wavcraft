//! Key/value preference lookup (`Settings::get`).

use super::super::schema::{
    DEVICE_DEFAULT, KEY_AMP_SCALE, KEY_AUTOSAVE, KEY_AUTOSCROLL, KEY_BRIGHTNESS, KEY_BUFFER, KEY_CACHE_MB, KEY_CHANNEL_LAYOUT, KEY_CONTEXT_CHANNELS,
    KEY_CONTRAST, KEY_CUSTOM_FPS, KEY_CUT_JOIN, KEY_EDGE, KEY_EXTEND_SELECTION, KEY_FACE, KEY_HOST, KEY_HUD_SELECTION, KEY_IN_MAP, KEY_INPUT,
    KEY_INTERVAL, KEY_JKL_STEPS, KEY_KEEP_DAYS, KEY_LARGE_CONTROLS, KEY_LAYOUT_STYLE, KEY_LOUDNESS_TARGET, KEY_MARKER_PATTERN, KEY_MONITOR_INPUT,
    KEY_OUT_MAP, KEY_OUTPUT, KEY_PLAYBACK_QUALITY, KEY_POSTROLL, KEY_PREROLL, KEY_RECORD_OFFSET, KEY_RECORDINGS_FOLDER, KEY_SAVE_META,
    KEY_SESSION_FOLDER, KEY_SHOW_HUD, KEY_SHOW_LEVELS, KEY_SPEC_DB_RANGE, KEY_SPEC_PALETTE, KEY_SPEC_PLAY_FREQS, KEY_SPEC_RESOLUTION, KEY_SPEC_SPLIT,
    KEY_SPEC_WINDOW, KEY_SRC_QUALITY, KEY_STARTUP_VIEW, KEY_THEME, KEY_TIME_DISPLAY, KEY_TRUE_PEAK, KEY_UI_ACCENT, KEY_WAVE_COLOUR, KEY_ZOOM_FACTOR,
    SYSTEM_DEFAULT, Settings,
};
use super::parse::unknown_key;
use crate::appearance;

impl Settings {
    /// The value of preference `key` as text (a device none is chosen for reads
    /// [`SYSTEM_DEFAULT`], an unset session folder reads empty).
    pub fn get(&self, key: &str) -> Result<String, String> {
        Ok(match key {
            KEY_SESSION_FOLDER => self.session_folder.as_deref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
            KEY_RECORDINGS_FOLDER => self.recordings_folder.as_deref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
            KEY_CUT_JOIN => self.cut_join_ms.to_string(),
            KEY_EDGE => self.edge_ms.to_string(),
            KEY_OUTPUT => self.output_device.clone().unwrap_or_else(|| SYSTEM_DEFAULT.to_string()),
            KEY_INPUT => self.input_device.clone().unwrap_or_else(|| SYSTEM_DEFAULT.to_string()),
            KEY_TIME_DISPLAY => self.time_display.name().to_string(),
            KEY_AMP_SCALE => self.amp_scale.name().to_string(),
            KEY_CHANNEL_LAYOUT => self.channel_layout.name().to_string(),
            KEY_CUSTOM_FPS => self.custom_fps.to_string(),
            KEY_SRC_QUALITY => self.src_quality.name().to_string(),
            KEY_PLAYBACK_QUALITY => self.playback_quality.as_str().to_string(),
            KEY_SAVE_META => self.save_include_metadata.to_string(),
            KEY_MARKER_PATTERN => self.marker_name_pattern.clone(),
            KEY_AUTOSCROLL => self.autoscroll.name().to_string(),
            KEY_JKL_STEPS => self.jkl_steps.iter().map(f32::to_string).collect::<Vec<_>>().join(","),
            KEY_PREROLL => self.preroll_s.to_string(),
            KEY_POSTROLL => self.postroll_s.to_string(),
            KEY_RECORD_OFFSET => self.record_offset_ms.to_string(),
            KEY_MONITOR_INPUT => self.monitor_input.to_string(),
            KEY_SPEC_WINDOW => self.spec_window.name().to_string(),
            KEY_SPEC_RESOLUTION => self.spec_resolution.to_string(),
            KEY_SPEC_DB_RANGE => self.spec_db_range.to_string(),
            KEY_SPEC_SPLIT => self.spec_split_pct.to_string(),
            KEY_SPEC_PLAY_FREQS => self.spec_play_selected_freqs.to_string(),
            KEY_LOUDNESS_TARGET => self.loudness_target_lufs.to_string(),
            KEY_TRUE_PEAK => self.true_peak_ceiling_dbtp.to_string(),
            KEY_ZOOM_FACTOR => self.zoom_factor.to_string(),
            KEY_EXTEND_SELECTION => self.extend_selection.name().to_string(),
            KEY_CONTEXT_CHANNELS => self.context_channel_editing.to_string(),
            KEY_LARGE_CONTROLS => self.large_controls.to_string(),
            KEY_SHOW_LEVELS => (if self.show_levels { "on" } else { "off" }).to_string(),
            KEY_SHOW_HUD => (if self.show_hud { "on" } else { "off" }).to_string(),
            KEY_HUD_SELECTION => (if self.hud_only_selection { "on" } else { "off" }).to_string(),
            KEY_THEME => self.theme.name().to_string(),
            KEY_LAYOUT_STYLE => self.layout_style.name().to_string(),
            KEY_UI_ACCENT => self.ui_accent.name().to_string(),
            KEY_STARTUP_VIEW => self.startup_view.name().to_string(),
            KEY_FACE => self.face.name().to_string(),
            KEY_WAVE_COLOUR => self.waveform_colour.name().to_string(),
            KEY_BRIGHTNESS => self.ui_brightness.to_string(),
            KEY_SPEC_PALETTE => self.spec_palette.name().to_string(),
            KEY_CONTRAST => self.ui_contrast.to_string(),
            KEY_AUTOSAVE => (if self.autosave_enabled { "on" } else { "off" }).to_string(),
            KEY_INTERVAL => self.autosave_interval_secs.to_string(),
            KEY_KEEP_DAYS => self.autosave_keep_days.to_string(),
            KEY_CACHE_MB => self.cache_mb.map_or_else(|| "default".to_string(), |m| m.to_string()),
            _ if key.starts_with("color.") => match self.colors.get(&key[6..]) {
                Some(c) => appearance::colour_text(c),
                None => return Err(unknown_key(key)),
            },
            KEY_HOST => self.audio_host.clone().unwrap_or_else(|| SYSTEM_DEFAULT.to_string()),
            KEY_BUFFER => self.buffer_frames.map_or_else(|| DEVICE_DEFAULT.to_string(), |n| n.to_string()),
            KEY_OUT_MAP => self.output_map.to_string(),
            KEY_IN_MAP => self.input_map.to_string(),
            _ => return Err(unknown_key(key)),
        })
    }
}
