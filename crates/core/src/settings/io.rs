//! Loading, parsing, validating, serializing, and saving `settings.txt`.

use super::NEXT_TEMP_FILE;
use super::cli_kv::{hex_encode, needs_hex, parse_bool, parse_flag, parse_view, path_to_native, unknown_key};
use super::schema::{
    DEFAULT_CUT_JOIN_MS, DEFAULT_EDGE_MS, FILE_ONLY_KEYS, KEY_AMP_SCALE, KEY_CHANNEL_LAYOUT, KEY_CUSTOM_FPS, KEY_CUT_JOIN, KEY_DITHER_SHAPING,
    KEY_DITHER_TYPE, KEY_EDGE, KEY_HIDDEN_PANELS, KEY_INPUT, KEY_LANGUAGE, KEY_LAYOUT_STYLE, KEY_MARKER_COLUMNS, KEY_METADATA_FIELDS, KEY_OUTPUT,
    KEY_PANEL_LAYOUT, KEY_PRESET, KEY_RECORDINGS_FOLDER, KEY_RIGHT_CLICK, KEY_SAVE_META, KEY_SESSION_FOLDER, KEY_SESSION_FOLDER_HEX, KEY_SNAP,
    KEY_SNAP_COARSE, KEY_SNAP_EDGES, KEY_SNAP_FINE, KEY_SNAP_MARKERS, KEY_SNAP_ZERO, KEY_SPECTRAL_VIEW, KEY_STATUS_FIELDS, KEY_SYNC_PLAYHEAD,
    KEY_SYNC_SELECTION, KEY_SYNC_ZOOM, KEY_TEMPO, KEY_THEME, KEY_TIME_DISPLAY, KEY_WHEEL_ZOOM, KEY_WORKSPACE, KEY_ZONE_SIZES, KEY_ZOOM_PRESETS, KEYS,
    LayoutStyle, MAX_BRIGHTNESS, MAX_CONTRAST, MIN_BRIGHTNESS, MIN_CONTRAST, MarkerColumns, OLD_KEY_SAVE_MARKERS, OLD_KEY_SAVE_METADATA, OLD_STUDIO,
    Settings, Theme,
};
use crate::appearance::Preset;
use crate::dither::{DitherType, Shaping};
use crate::snap::SnapSettings;
use crate::statusbar::StatusFields;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

impl Settings {
    /// The settings file: `<config dir>/wavcraft/settings.txt`, when the system has a config dir.
    pub fn default_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("wavcraft").join("settings.txt"))
    }

    /// Read `path`. A missing or unreadable file gives the defaults; lines it doesn't know are
    /// ignored.
    pub fn load(path: &Path) -> Settings {
        match std::fs::read_to_string(path) {
            Ok(text) => Settings::parse(&text),
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    log::warn!("could not read the settings file {}: {e}", path.display());
                }
                Settings::default()
            }
        }
    }

    /// Settings from the file's text.
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        let mut has_save_meta = false;
        let mut old_markers = None;
        let mut old_metadata = None;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            let key = key.trim();
            if key == KEY_PRESET {
                if let Some(p) =
                    Preset::from_value(value, |b| (MIN_BRIGHTNESS..=MAX_BRIGHTNESS).contains(&b), |c| (MIN_CONTRAST..=MAX_CONTRAST).contains(&c))
                {
                    s.store_preset(p);
                }
                continue;
            }
            if key == KEY_SAVE_META {
                has_save_meta = true;
            } else if key == OLD_KEY_SAVE_MARKERS {
                if let Ok(b) = parse_bool(key, value) {
                    old_markers = Some(b);
                }
                continue;
            } else if key == OLD_KEY_SAVE_METADATA {
                if let Ok(b) = parse_bool(key, value) {
                    old_metadata = Some(b);
                }
                continue;
            }
            match key {
                KEY_HIDDEN_PANELS => s.hidden_panels = value.split(',').map(str::trim).filter(|v| !v.is_empty()).map(String::from).collect(),
                KEY_PANEL_LAYOUT => s.panel_layout = value.to_string(),
                KEY_ZONE_SIZES => s.zone_sizes = value.to_string(),
                KEY_WORKSPACE => s.workspace = value.to_string(),
                // The snap switches (f49): a value that is not a switch leaves the default.
                KEY_SNAP | KEY_SNAP_ZERO | KEY_SNAP_COARSE | KEY_SNAP_FINE | KEY_SNAP_EDGES | KEY_SNAP_MARKERS => {
                    if let Some(on) = parse_flag(value) {
                        match key.trim() {
                            KEY_SNAP => s.snap.enabled = on,
                            KEY_SNAP_ZERO => s.snap.zero_crossings = on,
                            KEY_SNAP_COARSE => s.snap.ruler_coarse = on,
                            KEY_SNAP_FINE => s.snap.ruler_fine = on,
                            KEY_SNAP_MARKERS => s.snap.markers = on,
                            _ => s.snap.edges = on,
                        }
                    }
                }
                // Before 2026-12-09 the Charcoal theme and the Workbench layout were saved as "studio".
                KEY_THEME if value == OLD_STUDIO => s.theme = Theme::Charcoal,
                KEY_LAYOUT_STYLE if value == OLD_STUDIO => s.layout_style = LayoutStyle::Workbench,
                KEY_ZOOM_PRESETS => s.zoom_presets = crate::view::ZoomPresets::parse(value),
                KEY_MARKER_COLUMNS => s.marker_columns = MarkerColumns::from_list(value),
                KEY_METADATA_FIELDS => {
                    s.metadata_fields = Some(value.split(',').map(str::trim).filter(|v| !v.is_empty()).map(String::from).collect())
                }
                KEY_TEMPO => {
                    // `tempo = <bpm> <n>/<d> <document path>`: the path may hold spaces.
                    let mut it = value.splitn(3, char::is_whitespace);
                    let (bpm, meter, path) = (it.next(), it.next(), it.next().map(str::trim));
                    if let (Some(bpm), Some(meter), Some(path)) = (bpm, meter, path)
                        && let (Ok(bpm), Some((n, d))) = (bpm.parse::<f64>(), crate::tempo::Tempo::parse_meter(meter))
                        && let Some(t) = crate::tempo::Tempo::new(bpm, n, d)
                        && !path.is_empty()
                    {
                        s.tempos.insert(path.to_string(), t);
                    }
                }
                KEY_STATUS_FIELDS => s.status_fields = StatusFields::parse_list(value),
                KEY_SPECTRAL_VIEW => s.spectral_view = parse_view(value),
                KEY_SYNC_SELECTION => s.sync.selection = value.eq_ignore_ascii_case("true"),
                KEY_SYNC_ZOOM => s.sync.zoom = value.eq_ignore_ascii_case("true"),
                KEY_SYNC_PLAYHEAD => s.sync.playhead = value.eq_ignore_ascii_case("true"),
                // A value that doesn't fit its key leaves the default, as an unknown key is ignored.
                other => {
                    let _ = s.set(other, value);
                }
            }
        }
        if !has_save_meta && (old_markers.is_some() || old_metadata.is_some()) {
            s.save_include_metadata = !(old_markers == Some(false) && old_metadata == Some(false));
        }
        // The custom format carries the rate the file names, wherever the lines came.
        if let crate::view::TimeFormat::Custom(_) = s.time_display {
            s.time_display = crate::view::TimeFormat::Custom(s.custom_fps);
        }
        s
    }

    /// Check settings text strictly (an import uses this): every line is blank, a `#` comment,
    /// or `key = value` with a key this version knows, and a value this version accepts for a
    /// scalar key. The error names the line.
    pub fn validate(text: &str) -> Result<(), String> {
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { return Err(format!("line {} is not \"key = value\"", i + 1)) };
            let (key, value) = (key.trim(), value.trim());
            // `set` refuses a value that does not fit a scalar key; a key it does not know is still
            // fine when the file carries it on its own line (a list, a switch group, a preset).
            let probe = Settings::default().set(key, value);
            let known = KEYS.contains(&key) || FILE_ONLY_KEYS.contains(&key) || (key.starts_with("color.") && probe.is_ok());
            if !known {
                return Err(format!("line {} has a setting this version does not know ({key:?})", i + 1));
            }
            if let Err(e) = probe
                && e != unknown_key(key)
            {
                return Err(format!("line {}: {e}", i + 1));
            }
        }
        Ok(())
    }

    /// The config folder the settings file lives in (`<config dir>/wavcraft`).
    pub fn default_dir() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("wavcraft"))
    }

    /// The file's text for these settings.
    pub fn to_text(&self) -> String {
        let mut out = String::from("# WavCraft settings. One `key = value` per line.\n");
        out.push_str("# session_folder: where opened files are kept while you work on them (empty: the default).\n");
        match self.session_folder.as_deref() {
            // A path plain text can't hold comes back exactly from its hex bytes, which replace the plain line.
            Some(folder) if needs_hex(folder) => {
                out.push_str("# session_folder_hex: the session folder's bytes in hex, for a path with a newline, a leading or trailing space, or bytes that are not text.\n");
                out.push_str(&format!("{KEY_SESSION_FOLDER_HEX} = {}\n", hex_encode(&path_to_native(folder))));
            }
            folder => {
                let folder = folder.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                out.push_str(&format!("{KEY_SESSION_FOLDER} = {folder}\n"));
            }
        }
        if let Some(language) = &self.language {
            out.push_str("# language: the interface language's code (en, pseudo; absent: English).\n");
            out.push_str(&format!("{KEY_LANGUAGE} = {language}\n"));
        }
        if self.status_fields != StatusFields::default() {
            out.push_str("# status_fields: the status bar's fields that are shown, comma separated.\n");
            out.push_str(&format!("{KEY_STATUS_FIELDS} = {}\n", self.status_fields.to_list()));
        }
        if let Some(v) = &self.spectral_view {
            out.push_str("# spectral_view: the spectral display's lowest and highest Hz, and lin, log_partial or log.\n");
            out.push_str(&format!("{KEY_SPECTRAL_VIEW} = {} {} {}\n", v.min_hz, v.max_hz, v.scale().word()));
        }
        if self.wheel_zoom_playhead {
            out.push_str("# wheel_zoom: `playhead` zooms at the playhead; left out (the default), the wheel zooms at the pointer.\n");
            out.push_str(&format!("{KEY_WHEEL_ZOOM} = playhead\n"));
        }
        if !self.right_click_menu {
            out.push_str("# right_click: `extend` moves the nearest selection edge to a right-click; left out (the default), a right-click opens the context menu, as in Audition.\n");
            out.push_str(&format!("{KEY_RIGHT_CLICK} = extend\n"));
        }
        if !self.hidden_panels.is_empty() {
            out.push_str("# hidden_panels: ids of panels hidden in the Window menu, comma separated (empty: all shown).\n");
            out.push_str(&format!("{KEY_HIDDEN_PANELS} = {}\n", self.hidden_panels.join(",")));
        }
        // Only what differs from the defaults is written, so a default file keeps the old format.
        if self.cut_join_ms != DEFAULT_CUT_JOIN_MS || self.edge_ms != DEFAULT_EDGE_MS {
            out.push_str("# crossfade_*_ms: edit crossfades in milliseconds (Delete/Cut join, every other boundary); 0 turns one off.\n");
            out.push_str(&format!("{KEY_CUT_JOIN} = {}\n{KEY_EDGE} = {}\n", self.cut_join_ms, self.edge_ms));
        }
        if let Some(output_device) = &self.output_device {
            out.push_str(&format!("{KEY_OUTPUT} = {output_device}\n"));
        }
        if let Some(input_device) = &self.input_device {
            out.push_str(&format!("{KEY_INPUT} = {input_device}\n"));
        }
        if let Some(recordings_folder) = &self.recordings_folder {
            out.push_str(&format!("{KEY_RECORDINGS_FOLDER} = {}\n", recordings_folder.to_string_lossy()));
        }
        if self.time_display != crate::view::TimeFormat::default() {
            out.push_str("# time_display: decimal, compact, samples, smpte_24, smpte_25, smpte_2997df, smpte_2997ndf, smpte_30, smpte_5994, custom, cd75 or bars_beats (View > Time Display).\n");
            out.push_str(&format!("{KEY_TIME_DISPLAY} = {}\n", self.time_display.name()));
        }
        // The sync lines are written only when one is on, so a file without them keeps its old format.
        if self.sync.any() {
            out.push_str("# sync_selection, sync_zoom, sync_playhead (true/false): carry the selection, the zoom and scroll, or the cursor over when switching documents.\n");
            out.push_str(&format!(
                "{KEY_SYNC_SELECTION} = {}\n{KEY_SYNC_ZOOM} = {}\n{KEY_SYNC_PLAYHEAD} = {}\n",
                self.sync.selection, self.sync.zoom, self.sync.playhead
            ));
        }
        // Tempo lines are written only for documents that have one (Bars and Beats), so a file without them keeps its old format.
        if !self.tempos.is_empty() {
            out.push_str("# tempo: beats a minute, time signature and document, one line per document (Bars and Beats).\n");
            for (path, t) in &self.tempos {
                out.push_str(&format!("{KEY_TEMPO} = {} {} {path}\n", t.bpm_text(), t.meter_text()));
            }
        }
        // The rate is written only when it isn't the default or a custom format needs it, so a default file stays as it was.
        if self.amp_scale != crate::view::AmpScale::default() {
            out.push_str(&format!("{KEY_AMP_SCALE} = {}\n", self.amp_scale.name()));
        }
        if self.zoom_presets != crate::view::ZoomPresets::default() {
            out.push_str("# zoom_presets: the five Zoom to Time slots, in seconds, comma separated.\n");
            out.push_str(&format!("{KEY_ZOOM_PRESETS} = {}\n", self.zoom_presets.to_text()));
        }
        if self.channel_layout != crate::channels::ChannelLayout::default() {
            out.push_str(&format!("{KEY_CHANNEL_LAYOUT} = {}\n", self.channel_layout.name()));
        }
        if self.custom_fps != crate::smpte::CUSTOM_DEFAULT_FPS || matches!(self.time_display, crate::view::TimeFormat::Custom(_)) {
            out.push_str("# custom_fps: frames a second of the custom time display, 2 to 1000.\n");
            out.push_str(&format!("{KEY_CUSTOM_FPS} = {}\n", self.custom_fps));
        }
        if !self.panel_layout.is_empty() || !self.zone_sizes.is_empty() {
            out.push_str("# panel_layout: dock zones and tab order, `zone:id,id;zone:id` (a * marks the front tab); zone_sizes: points.\n");
            out.push_str(&format!("{KEY_PANEL_LAYOUT} = {}\n{KEY_ZONE_SIZES} = {}\n", self.panel_layout, self.zone_sizes));
        }
        if !self.workspace.is_empty() {
            out.push_str(&format!("# workspace: the workspace in use (Window › Workspace; empty: Default).\n{KEY_WORKSPACE} = {}\n", self.workspace));
        }
        // Written only when a switch differs from its default, so a default file keeps the old format.
        if self.snap != SnapSettings::default() {
            out.push_str("# snap_*: what snapping pulls to (1 on, 0 off): all, zero crossings, ruler major ticks, ruler minor ticks, selection edges and cursor, markers.\n");
            let n = &self.snap;
            for (key, on) in [
                (KEY_SNAP, n.enabled),
                (KEY_SNAP_ZERO, n.zero_crossings),
                (KEY_SNAP_COARSE, n.ruler_coarse),
                (KEY_SNAP_FINE, n.ruler_fine),
                (KEY_SNAP_EDGES, n.edges),
                (KEY_SNAP_MARKERS, n.markers),
            ] {
                out.push_str(&format!("{key} = {}\n", u8::from(on)));
            }
        }
        if self.marker_columns != MarkerColumns::default() {
            out.push_str("# marker_columns: the Markers panel's columns (start, end, duration, type, description).\n");
            out.push_str(&format!("{KEY_MARKER_COLUMNS} = {}\n", self.marker_columns.to_list()));
        }
        if let Some(fields) = &self.metadata_fields {
            out.push_str("# metadata_fields: what file lists show (Metadata Display), comma separated.\n");
            out.push_str(&format!("{KEY_METADATA_FIELDS} = {}\n", fields.join(",")));
        }
        // Preferences from the Preferences pages: a key is written only when it differs from its
        // default, so a default file keeps the old format (see KEYS).
        let defaults = Settings::default();
        let mut block = String::new();
        for k in KEYS[5..].iter().copied().filter(|k| *k != KEY_TIME_DISPLAY && *k != KEY_RECORDINGS_FOLDER) {
            let v = self.get(k).unwrap_or_default();
            if v != defaults.get(k).unwrap_or_default() {
                block.push_str(&format!("{k} = {v}\n"));
            }
        }
        if !block.is_empty() {
            out.push_str("# Preferences pages (non-default values only; the keys are listed in KEYS).\n");
            out.push_str(&block);
        }
        for p in &self.presets {
            out.push_str(&format!("{KEY_PRESET} = {}\n", p.to_value()));
        }
        if self.dither {
            out.push_str("# dither: dither when reducing bit depth, on or off (off by default, as in Audition).\n");
            out.push_str("dither = on\n");
        }
        if self.dither_type != DitherType::Triangular || self.dither_shaping != Shaping::None {
            out.push_str("# dither_type, dither_shaping: the Convert Sample Type dither type (triangular or rectangular; default triangular) and noise shaping (none, light or strong; default none), written only when not the default.\n");
            if self.dither_type != DitherType::Triangular {
                out.push_str(&format!("{KEY_DITHER_TYPE} = {}\n", self.dither_type.name()));
            }
            if self.dither_shaping != Shaping::None {
                out.push_str(&format!("{KEY_DITHER_SHAPING} = {}\n", self.dither_shaping.name()));
            }
        }
        out
    }

    /// Write the settings to `path` (its folder made if missing), keeping lines for other groups.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file_name = path.file_name().unwrap_or_default().to_string_lossy();
        self.save_with_names(path, || {
            let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            format!("{file_name}.{}.{nanos}.{}.tmp", std::process::id(), NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed))
        })
    }

    fn save_with_names(&self, path: &Path, mut next_name: impl FnMut() -> String) -> io::Result<()> {
        let existing = std::fs::read_to_string(path).unwrap_or_default();
        let text = self.merge_into(&existing);
        // Create the temp file exclusively (O_EXCL: never follows a symlink, never truncates)
        // under a unique name; if the name is taken, try another.
        for _ in 0..16 {
            let tmp = path.with_file_name(next_name());
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp) {
                Ok(mut file) => {
                    let written = io::Write::write_all(&mut file, text.as_bytes());
                    drop(file);
                    if let Err(error) = written {
                        let _ = std::fs::remove_file(&tmp);
                        return Err(error);
                    }
                    if let Err(error) = std::fs::rename(&tmp, path) {
                        let _ = std::fs::remove_file(&tmp);
                        return Err(error);
                    }
                    return Ok(());
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(io::ErrorKind::AlreadyExists, "no unused temporary file name found"))
    }

    /// Replace settings keys and the comments `to_text` writes, retaining every line owned by another preferences group.
    fn merge_into(&self, existing: &str) -> String {
        let mut out = String::new();
        for segment in existing.split_inclusive('\n') {
            let line = segment.trim();
            let ours = line.split_once('=').is_some_and(|(key, _)| {
                let key = key.trim();
                KEYS.contains(&key) || FILE_ONLY_KEYS.contains(&key)
            });
            if !ours && !OWN_COMMENTS.iter().any(|c| line.starts_with(c)) {
                out.push_str(segment);
            }
        }
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&self.to_text());
        out
    }
}

/// The start of every comment line `Settings::to_text` can write. `merge_into` drops the old
/// file's copies of these, so each save leaves one copy; other modules' comments are kept.
const OWN_COMMENTS: [&str; 24] = [
    "# WavCraft settings.",
    "# session_folder:",
    "# session_folder_hex:",
    "# language:",
    "# status_fields:",
    "# spectral_view:",
    "# right_click:",
    "# wheel_zoom:",
    "# hidden_panels:",
    "# crossfade_*_ms:",
    "# save_include_metadata:",
    "# time_display:",
    "# sync_selection, sync_zoom, sync_playhead",
    "# tempo:",
    "# zoom_presets:",
    "# custom_fps:",
    "# panel_layout:",
    "# workspace:",
    "# snap_*:",
    "# marker_columns:",
    "# metadata_fields:",
    "# Preferences pages (",
    "# dither:",
    "# dither_type, dither_shaping:",
];

#[cfg(test)]
mod tests {
    use super::Settings;
    use std::path::PathBuf;

    fn unique_folder(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        std::env::temp_dir().join(format!("wavcraft-q371-{tag}-{}-{nanos}", std::process::id()))
    }

    #[cfg(unix)]
    #[test]
    fn q431_symlink_at_predicted_temp_name_keeps_its_target() -> Result<(), String> {
        let folder = unique_folder("q431-symlink");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let victim = folder.join("recording.wav");
        std::fs::write(&victim, b"KEEP-ME-0123456789").map_err(|e| e.to_string())?;
        let before = std::fs::read(&victim).map_err(|e| e.to_string())?;
        assert_eq!(before, b"KEEP-ME-0123456789".to_vec(), "FIXTURE CHECK: victim does not hold the 18 bytes");

        let decoy = folder.join("settings.txt.decoy.tmp");
        std::os::unix::fs::symlink(&victim, &decoy).map_err(|e| e.to_string())?;
        let second = folder.join("settings.txt.retry.tmp");
        let mut calls = 0;
        let settings = Settings { session_folder: Some(PathBuf::from("/w-new")), ..Default::default() };
        let saved = settings.save_with_names(&folder.join("settings.txt"), || {
            calls += 1;
            if calls == 1 { "settings.txt.decoy.tmp".into() } else { "settings.txt.retry.tmp".into() }
        });
        assert!(saved.is_ok(), "save failed: {saved:?}");
        assert_eq!(calls, 2);
        let after = std::fs::read(&victim).map_err(|e| e.to_string())?;
        assert_eq!(after, b"KEEP-ME-0123456789".to_vec());
        assert_eq!(std::fs::read_link(&decoy).map_err(|e| e.to_string())?, victim);
        assert_eq!(
            std::fs::read_to_string(folder.join("settings.txt")).map_err(|e| e.to_string())?,
            "# WavCraft settings. One `key = value` per line.\n# session_folder: where opened files are kept while you work on them (empty: the default).\nsession_folder = /w-new\n"
        );
        assert!(!second.exists());
        let _ = std::fs::remove_dir_all(&folder);
        Ok(())
    }

    #[test]
    fn q431_regular_file_at_predicted_temp_name_is_not_overwritten() -> Result<(), String> {
        let folder = unique_folder("q431-regular");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let decoy = folder.join("settings.txt.decoy.tmp");
        std::fs::write(&decoy, b"KEEP-ME-0123456789").map_err(|e| e.to_string())?;
        let second = folder.join("settings.txt.retry.tmp");
        let mut calls = 0;
        let settings = Settings { session_folder: Some(PathBuf::from("/w-new")), ..Default::default() };
        let saved = settings.save_with_names(&folder.join("settings.txt"), || {
            calls += 1;
            if calls == 1 { "settings.txt.decoy.tmp".into() } else { "settings.txt.retry.tmp".into() }
        });
        assert!(saved.is_ok(), "save failed: {saved:?}");
        assert_eq!(calls, 2);
        assert_eq!(std::fs::read(&decoy).map_err(|e| e.to_string())?, b"KEEP-ME-0123456789");
        let text = std::fs::read_to_string(folder.join("settings.txt")).map_err(|e| e.to_string())?;
        assert_eq!(
            text,
            "# WavCraft settings. One `key = value` per line.\n# session_folder: where opened files are kept while you work on them (empty: the default).\nsession_folder = /w-new\n"
        );
        assert!(!second.exists());
        let _ = std::fs::remove_dir_all(&folder);
        Ok(())
    }

    #[test]
    fn empty_hidden_panels_keep_the_old_file_format() {
        let settings = Settings { session_folder: Some(PathBuf::from("/w-new")), hidden_panels: Vec::new(), ..Default::default() };
        assert_eq!(
            settings.to_text(),
            "# WavCraft settings. One `key = value` per line.\n# session_folder: where opened files are kept while you work on them (empty: the default).\nsession_folder = /w-new\n"
        );
    }

    #[test]
    fn hidden_panels_are_written_and_read_back() {
        let settings = Settings {
            session_folder: Some(PathBuf::from("/w-new")),
            hidden_panels: vec!["history".to_string(), "waveform".to_string()],
            ..Default::default()
        };
        let text = settings.to_text();
        assert_eq!(
            text,
            "# WavCraft settings. One `key = value` per line.\n# session_folder: where opened files are kept while you work on them (empty: the default).\nsession_folder = /w-new\n# hidden_panels: ids of panels hidden in the Window menu, comma separated (empty: all shown).\nhidden_panels = history,waveform\n"
        );
        assert_eq!(Settings::parse(&text), settings);
    }
}

#[cfg(test)]
mod tempo_tests {
    use super::Settings;
    use crate::tempo::Tempo;
    use std::path::Path;

    #[test]
    fn a_documents_tempo_is_saved_and_read_back() {
        let mut s = Settings::default();
        let doc = Path::new("/tmp/some folder/a song.wav");
        assert_eq!(s.tempo_for(doc), Tempo::default());
        s.set_tempo_for(doc, Tempo::new(93.5, 3, 4).unwrap());
        s.time_display = crate::view::TimeFormat::BarsBeats;
        let back = Settings::parse(&s.to_text());
        assert_eq!(back, s);
        assert_eq!(back.tempo_for(doc), Tempo::new(93.5, 3, 4).unwrap());
        assert_eq!(back.tempo_for(Path::new("/tmp/other.wav")), Tempo::default());
    }

    #[test]
    fn a_bad_tempo_line_is_ignored() {
        let s = Settings::parse("tempo = 5 4/4 /a.wav\ntempo = 120 4/3 /b.wav\ntempo = abc 4/4 /c.wav\ntempo = 120 4/4\ntempo = 100 6/8 /d.wav\n");
        assert_eq!(s.tempos.len(), 1);
        assert_eq!(s.tempo_for(Path::new("/d.wav")), Tempo::new(100.0, 6, 8).unwrap());
    }
}
