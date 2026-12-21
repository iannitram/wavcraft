//! Key/value preference mutation (`Settings::set`).

mod ui_and_system;

use super::super::schema::{
    AutoScroll, DEFAULT_MARKER_PATTERN, KEY_AMP_SCALE, KEY_AUTOSCROLL, KEY_CHANNEL_LAYOUT, KEY_CUSTOM_FPS, KEY_CUT_JOIN, KEY_DITHER,
    KEY_DITHER_SHAPING, KEY_DITHER_TYPE, KEY_EDGE, KEY_INPUT, KEY_JKL_STEPS, KEY_LANGUAGE, KEY_MARKER_PATTERN, KEY_MONITOR_INPUT, KEY_OUTPUT,
    KEY_PLAYBACK_QUALITY, KEY_POSTROLL, KEY_PREROLL, KEY_RECORD_OFFSET, KEY_RECORDINGS_FOLDER, KEY_SAVE_META, KEY_SESSION_FOLDER,
    KEY_SESSION_FOLDER_HEX, KEY_SRC_QUALITY, KEY_TIME_DISPLAY, MAX_CROSSFADE_MS, MAX_MARKER_PATTERN_CHARS, MAX_RECORD_OFFSET_MS, SYSTEM_DEFAULT,
    Settings, SrcQuality,
};
use super::parse::{parse_bool, parse_on_off, parse_roll, parse_steps};
use super::path_hex::{hex_decode, path_from_native};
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
            _ => self.set_ui_and_system(key, value)?,
        }
        Ok(())
    }
}
