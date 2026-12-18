//! Key/value preference mutation (`Settings::set`).

use super::super::schema::{
    AutoScroll, CACHE_MB_RANGE, DEFAULT_MARKER_PATTERN, DEVICE_DEFAULT, ExtendSelection, Face, INTERVAL_RANGE, KEEP_DAYS_RANGE, KEY_AMP_SCALE,
    KEY_AUTOSAVE, KEY_AUTOSCROLL, KEY_BRIGHTNESS, KEY_BUFFER, KEY_CACHE_MB, KEY_CHANNEL_LAYOUT, KEY_CONTEXT_CHANNELS, KEY_CONTRAST, KEY_CUSTOM_FPS,
    KEY_CUT_JOIN, KEY_DITHER, KEY_DITHER_SHAPING, KEY_DITHER_TYPE, KEY_EDGE, KEY_EXTEND_SELECTION, KEY_FACE, KEY_HOST, KEY_IN_MAP, KEY_INPUT,
    KEY_INTERVAL, KEY_JKL_STEPS, KEY_KEEP_DAYS, KEY_LANGUAGE, KEY_LARGE_CONTROLS, KEY_LAYOUT_STYLE, KEY_LOUDNESS_TARGET, KEY_MARKER_PATTERN,
    KEY_MONITOR_INPUT, KEY_OUT_MAP, KEY_OUTPUT, KEY_PLAYBACK_QUALITY, KEY_POSTROLL, KEY_PREROLL, KEY_RECORD_OFFSET, KEY_RECORDINGS_FOLDER,
    KEY_RIGHT_CLICK, KEY_SAVE_META, KEY_SESSION_FOLDER, KEY_SESSION_FOLDER_HEX, KEY_SHOW_LEVELS, KEY_SPEC_DB_RANGE, KEY_SPEC_PALETTE,
    KEY_SPEC_PLAY_FREQS, KEY_SPEC_RESOLUTION, KEY_SPEC_SPLIT, KEY_SPEC_WINDOW, KEY_SRC_QUALITY, KEY_STARTUP_VIEW, KEY_THEME, KEY_TIME_DISPLAY,
    KEY_TRUE_PEAK, KEY_UI_ACCENT, KEY_WAVE_COLOUR, KEY_WHEEL_ZOOM, KEY_ZOOM_FACTOR, LayoutStyle, MAX_BRIGHTNESS, MAX_BUFFER_FRAMES, MAX_CONTRAST,
    MAX_CROSSFADE_MS, MAX_LOUDNESS_TARGET_LUFS, MAX_MARKER_PATTERN_CHARS, MAX_RECORD_OFFSET_MS, MAX_SPEC_DB_RANGE, MAX_SPEC_SPLIT_PCT,
    MAX_TRUE_PEAK_DBTP, MAX_ZOOM_FACTOR, MIN_BRIGHTNESS, MIN_CONTRAST, MIN_LOUDNESS_TARGET_LUFS, MIN_SPEC_DB_RANGE, MIN_SPEC_SPLIT_PCT,
    MIN_TRUE_PEAK_DBTP, MIN_ZOOM_FACTOR, SPEC_RESOLUTIONS, SYSTEM_DEFAULT, Settings, SpecPalette, SpecWindow, SrcQuality, StartupView, Theme,
    UiAccent, WaveColour,
};
use super::parse::{choose, parse_bool, parse_in, parse_on_off, parse_range, parse_roll, parse_steps, unknown_key};
use super::path_hex::{hex_decode, path_from_native};
use crate::appearance;
use crate::chanmap::ChannelMap;
use crate::dither::{DitherType, Shaping};
use std::path::PathBuf;

impl Settings {
    /// Set preference `key` from text. A value that doesn't fit changes nothing.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        // A session folder is kept exactly as given: its spaces and newlines are part of it.
        if key == KEY_SESSION_FOLDER {
            self.session_folder = (!value.is_empty()).then(|| PathBuf::from(value));
            return Ok(());
        }
        let value = value.trim();
        let device = |v: &str| (!v.is_empty() && v != SYSTEM_DEFAULT).then(|| v.to_string());
        let ms = |v: &str| match v.parse::<u32>() {
            Ok(n) if n <= MAX_CROSSFADE_MS => Ok(n),
            _ => Err(format!("{key} is a whole number of milliseconds, 0 to {MAX_CROSSFADE_MS}")),
        };
        match key {
            KEY_RECORDINGS_FOLDER => self.recordings_folder = (!value.is_empty()).then(|| PathBuf::from(value)),
            KEY_SESSION_FOLDER_HEX => {
                self.session_folder = Some(
                    hex_decode(value)
                        .and_then(|b| path_from_native(&b))
                        .ok_or_else(|| format!("{key} is the hex of a path's bytes (an even number of hex digits)"))?,
                )
            }
            KEY_LANGUAGE => self.language = (!value.is_empty()).then(|| value.to_string()),
            // Only exactly `on` turns it on; the last line in the file wins.
            KEY_DITHER => self.dither = value == "on",
            KEY_DITHER_TYPE => {
                self.dither_type = match DitherType::parse(value) {
                    Some(t @ (DitherType::Triangular | DitherType::Rectangular)) => t,
                    _ => return Err(format!("{key} is triangular or rectangular")),
                };
            }
            KEY_DITHER_SHAPING => {
                self.dither_shaping = Shaping::parse(value).ok_or_else(|| format!("{key} is none, light or strong"))?;
            }
            KEY_CUT_JOIN => self.cut_join_ms = ms(value)?,
            KEY_EDGE => self.edge_ms = ms(value)?,
            KEY_OUTPUT => self.output_device = device(value),
            KEY_INPUT => self.input_device = device(value),
            KEY_TIME_DISPLAY => {
                let f = crate::view::TimeFormat::from_name(value).ok_or_else(|| format!("{key} is one of decimal, compact, samples, smpte_24, smpte_25, smpte_2997df, smpte_2997ndf, smpte_30, smpte_5994, custom, cd75, bars_beats"))?;
                self.time_display = if let crate::view::TimeFormat::Custom(_) = f { crate::view::TimeFormat::Custom(self.custom_fps) } else { f };
            }
            KEY_AMP_SCALE => {
                self.amp_scale = crate::view::AmpScale::parse(value).ok_or_else(|| format!("{key} is one of db, percent, samples, normalized"))?;
            }
            KEY_CHANNEL_LAYOUT => {
                self.channel_layout = crate::channels::ChannelLayout::parse(value).ok_or_else(|| format!("{key} is stacked or layered"))?;
            }
            KEY_CUSTOM_FPS => {
                let rate = value
                    .parse::<u32>()
                    .ok()
                    .and_then(crate::smpte::SmpteRate::custom)
                    .ok_or_else(|| format!("{key} is a whole number of frames a second, 2 to 1000"))?;
                self.custom_fps = rate.nominal() as u16;
                if let crate::view::TimeFormat::Custom(_) = self.time_display {
                    self.time_display = crate::view::TimeFormat::Custom(self.custom_fps);
                }
            }
            KEY_SRC_QUALITY => {
                self.src_quality = SrcQuality::from_name(value).ok_or_else(|| format!("{key} is one of low, medium, high, best"))?;
            }
            KEY_PLAYBACK_QUALITY => {
                self.playback_quality = crate::resample::Quality::parse(value).ok_or_else(|| format!("{key} is fast or high"))?;
            }
            KEY_SAVE_META => self.save_include_metadata = parse_on_off(key, value)?,
            KEY_MARKER_PATTERN => {
                let n = value.chars().count();
                if n == 0 || n > MAX_MARKER_PATTERN_CHARS || value.chars().any(char::is_control) {
                    return Err(format!("{key} is 1 to {MAX_MARKER_PATTERN_CHARS} characters on one line, e.g. {DEFAULT_MARKER_PATTERN}"));
                }
                self.marker_name_pattern = value.to_string();
            }
            KEY_AUTOSCROLL => {
                self.autoscroll = AutoScroll::from_name(value).ok_or_else(|| format!("{key} is one of pagewise, centred, off"))?;
            }
            KEY_JKL_STEPS => self.jkl_steps = parse_steps(key, value)?,
            KEY_PREROLL => self.preroll_s = parse_roll(key, value)?,
            KEY_POSTROLL => self.postroll_s = parse_roll(key, value)?,
            KEY_RECORD_OFFSET => {
                self.record_offset_ms = match value.parse::<i32>() {
                    Ok(n) if n.abs() <= MAX_RECORD_OFFSET_MS => n,
                    _ => return Err(format!("{key} is a whole number of milliseconds, -{MAX_RECORD_OFFSET_MS} to {MAX_RECORD_OFFSET_MS}")),
                }
            }
            KEY_MONITOR_INPUT => self.monitor_input = parse_bool(key, value)?,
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
            KEY_HOST => self.audio_host = device(value),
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
