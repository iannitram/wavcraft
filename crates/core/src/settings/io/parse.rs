//! Parsing and strict import validation of `settings.txt` text.

use crate::appearance::Preset;
use crate::settings::cli_kv::{parse_bool, parse_flag, parse_view, unknown_key};
use crate::settings::schema::{
    FILE_ONLY_KEYS, KEY_HIDDEN_PANELS, KEY_LAYOUT_STYLE, KEY_MARKER_COLUMNS, KEY_METADATA_FIELDS, KEY_PANEL_LAYOUT, KEY_PRESET, KEY_SAVE_META,
    KEY_SNAP, KEY_SNAP_COARSE, KEY_SNAP_EDGES, KEY_SNAP_FINE, KEY_SNAP_MARKERS, KEY_SNAP_ZERO, KEY_SPECTRAL_VIEW, KEY_STATUS_FIELDS,
    KEY_SYNC_PLAYHEAD, KEY_SYNC_SELECTION, KEY_SYNC_ZOOM, KEY_TEMPO, KEY_THEME, KEY_WORKSPACE, KEY_ZONE_SIZES, KEY_ZOOM_PRESETS, KEYS, LayoutStyle,
    MAX_BRIGHTNESS, MAX_CONTRAST, MIN_BRIGHTNESS, MIN_CONTRAST, MarkerColumns, OLD_KEY_SAVE_MARKERS, OLD_KEY_SAVE_METADATA, OLD_STUDIO, Settings,
    Theme,
};
use crate::statusbar::StatusFields;

impl Settings {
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
}
