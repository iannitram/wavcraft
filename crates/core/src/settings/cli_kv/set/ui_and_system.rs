//! Spectral, appearance, autosave, cache, and hardware routing arms for `Settings::set`.

use super::super::super::schema::{
    CACHE_MB_RANGE, DEVICE_DEFAULT, ExtendSelection, Face, INTERVAL_RANGE, KEEP_DAYS_RANGE, KEY_AUTOSAVE, KEY_BRIGHTNESS, KEY_BUFFER, KEY_CACHE_MB,
    KEY_CONTEXT_CHANNELS, KEY_CONTRAST, KEY_EXTEND_SELECTION, KEY_FACE, KEY_HOST, KEY_HUD_SELECTION, KEY_IN_MAP, KEY_INTERVAL, KEY_KEEP_DAYS,
    KEY_LARGE_CONTROLS, KEY_LAYOUT_STYLE, KEY_LOUDNESS_TARGET, KEY_OUT_MAP, KEY_RIGHT_CLICK, KEY_SHOW_HUD, KEY_SHOW_LEVELS, KEY_SPEC_DB_RANGE,
    KEY_SPEC_PALETTE, KEY_SPEC_PLAY_FREQS, KEY_SPEC_RESOLUTION, KEY_SPEC_SPLIT, KEY_SPEC_WINDOW, KEY_STARTUP_VIEW, KEY_THEME, KEY_TRUE_PEAK,
    KEY_UI_ACCENT, KEY_WAVE_COLOUR, KEY_WHEEL_ZOOM, KEY_ZOOM_FACTOR, LayoutStyle, MAX_BRIGHTNESS, MAX_BUFFER_FRAMES, MAX_CONTRAST,
    MAX_LOUDNESS_TARGET_LUFS, MAX_SPEC_DB_RANGE, MAX_SPEC_SPLIT_PCT, MAX_TRUE_PEAK_DBTP, MAX_ZOOM_FACTOR, MIN_BRIGHTNESS, MIN_CONTRAST,
    MIN_LOUDNESS_TARGET_LUFS, MIN_SPEC_DB_RANGE, MIN_SPEC_SPLIT_PCT, MIN_TRUE_PEAK_DBTP, MIN_ZOOM_FACTOR, SPEC_RESOLUTIONS, SYSTEM_DEFAULT, Settings,
    SpecPalette, SpecWindow, StartupView, Theme, UiAccent, WaveColour,
};
use super::super::parse::{choose, parse_bool, parse_in, parse_on_off, parse_range, unknown_key};
use crate::appearance;
use crate::chanmap::ChannelMap;

impl Settings {
    /// Apply spectral, loudness, UI/theme, autosave/cache, and hardware routing preference keys.
    pub(super) fn set_ui_and_system(&mut self, key: &str, value: &str) -> Result<(), String> {
        match key {
            KEY_SPEC_WINDOW => self.spec_window = choose(key, value, SpecWindow::from_name, SpecWindow::NAMES)?,
            KEY_SPEC_RESOLUTION => {
                self.spec_resolution = match value.parse::<u32>() {
                    Ok(n) if SPEC_RESOLUTIONS.contains(&n) => n,
                    _ => return Err(format!("{key} is one of {}", SPEC_RESOLUTIONS.map(|n| n.to_string()).join(", "))),
                }
            }
            KEY_SPEC_DB_RANGE => {
                self.spec_db_range = match value.parse::<u32>() {
                    Ok(n) if (MIN_SPEC_DB_RANGE..=MAX_SPEC_DB_RANGE).contains(&n) => n,
                    _ => return Err(format!("{key} is a whole number of dB, {MIN_SPEC_DB_RANGE} to {MAX_SPEC_DB_RANGE}")),
                }
            }
            KEY_SPEC_SPLIT => {
                self.spec_split_pct = match value.parse::<u32>() {
                    Ok(n) if (MIN_SPEC_SPLIT_PCT..=MAX_SPEC_SPLIT_PCT).contains(&n) => n,
                    _ => return Err(format!("{key} is a whole percent, {MIN_SPEC_SPLIT_PCT} to {MAX_SPEC_SPLIT_PCT}")),
                }
            }
            KEY_SPEC_PLAY_FREQS => self.spec_play_selected_freqs = parse_bool(key, value)?,
            KEY_LOUDNESS_TARGET => {
                self.loudness_target_lufs = parse_range(key, value, MIN_LOUDNESS_TARGET_LUFS, MAX_LOUDNESS_TARGET_LUFS, "LUFS")?;
            }
            KEY_TRUE_PEAK => self.true_peak_ceiling_dbtp = parse_range(key, value, MIN_TRUE_PEAK_DBTP, MAX_TRUE_PEAK_DBTP, "dBTP")?,
            KEY_ZOOM_FACTOR => self.zoom_factor = parse_range(key, value, MIN_ZOOM_FACTOR, MAX_ZOOM_FACTOR, "times")?,
            // `extend` keeps the old right-click (the nearest selection edge moves to the click); anything else is the menu.
            KEY_RIGHT_CLICK => self.right_click_menu = !value.eq_ignore_ascii_case("extend"),
            KEY_WHEEL_ZOOM => self.wheel_zoom_playhead = value.eq_ignore_ascii_case("playhead"),
            KEY_EXTEND_SELECTION => self.extend_selection = choose(key, value, ExtendSelection::from_name, ExtendSelection::NAMES)?,
            KEY_CONTEXT_CHANNELS => self.context_channel_editing = parse_bool(key, value)?,
            KEY_LARGE_CONTROLS => self.large_controls = parse_bool(key, value)?,
            KEY_SHOW_LEVELS => self.show_levels = parse_on_off(key, value)?,
            KEY_SHOW_HUD => self.show_hud = parse_on_off(key, value)?,
            KEY_HUD_SELECTION => self.hud_only_selection = parse_on_off(key, value)?,
            KEY_THEME => self.theme = choose(key, value, Theme::from_name, Theme::NAMES)?,
            KEY_LAYOUT_STYLE => self.layout_style = choose(key, value, LayoutStyle::from_name, LayoutStyle::NAMES)?,
            KEY_UI_ACCENT => self.ui_accent = choose(key, value, UiAccent::from_name, UiAccent::NAMES)?,
            KEY_STARTUP_VIEW => self.startup_view = choose(key, value, StartupView::from_name, StartupView::NAMES)?,
            KEY_FACE => self.face = choose(key, value, Face::from_name, Face::NAMES)?,
            KEY_WAVE_COLOUR => self.waveform_colour = choose(key, value, WaveColour::from_name, WaveColour::NAMES)?,
            KEY_BRIGHTNESS => self.ui_brightness = parse_range(key, value, MIN_BRIGHTNESS, MAX_BRIGHTNESS, "(1 is normal)")?,
            KEY_SPEC_PALETTE => self.spec_palette = choose(key, value, SpecPalette::from_name, SpecPalette::NAMES)?,
            KEY_CONTRAST => self.ui_contrast = parse_range(key, value, MIN_CONTRAST, MAX_CONTRAST, "(1 is normal)")?,
            KEY_AUTOSAVE => self.autosave_enabled = parse_on_off(key, value)?,
            KEY_INTERVAL => self.autosave_interval_secs = parse_in(key, value, &INTERVAL_RANGE)?,
            KEY_KEEP_DAYS => self.autosave_keep_days = parse_in(key, value, &KEEP_DAYS_RANGE)?,
            KEY_CACHE_MB => {
                self.cache_mb = if value.is_empty() || value == "default" { None } else { Some(parse_in(key, value, &CACHE_MB_RANGE)?) };
            }
            _ if key.starts_with("color.") => {
                let colour = appearance::parse_colour(key, value)?;
                match self.colors.slot(&key[6..]) {
                    Some(slot) => *slot = colour,
                    None => return Err(unknown_key(key)),
                }
            }
            KEY_HOST => self.audio_host = (!value.is_empty() && value != SYSTEM_DEFAULT).then(|| value.to_string()),
            KEY_BUFFER => {
                self.buffer_frames = match value {
                    "" | "0" | DEVICE_DEFAULT => None,
                    v => match v.parse::<u32>() {
                        Ok(n) if n <= MAX_BUFFER_FRAMES => Some(n),
                        _ => return Err(format!("{key} is a whole number of frames, 1 to {MAX_BUFFER_FRAMES} (0: the device default)")),
                    },
                }
            }
            KEY_OUT_MAP => self.output_map = ChannelMap::parse(value)?,
            KEY_IN_MAP => self.input_map = ChannelMap::parse(value)?,
            _ => return Err(unknown_key(key)),
        }
        Ok(())
    }
}
