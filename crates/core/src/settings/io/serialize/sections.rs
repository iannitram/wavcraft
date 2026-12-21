//! Tail sections of `Settings::to_text` (display, layout, snapping, preferences, and dither).

use crate::dither::{DitherType, Shaping};
use crate::settings::schema::{
    KEY_AMP_SCALE, KEY_CHANNEL_LAYOUT, KEY_CUSTOM_FPS, KEY_DITHER_SHAPING, KEY_DITHER_TYPE, KEY_MARKER_COLUMNS, KEY_METADATA_FIELDS,
    KEY_PANEL_LAYOUT, KEY_PRESET, KEY_RECORDINGS_FOLDER, KEY_SNAP, KEY_SNAP_COARSE, KEY_SNAP_EDGES, KEY_SNAP_FINE, KEY_SNAP_MARKERS, KEY_SNAP_ZERO,
    KEY_TIME_DISPLAY, KEY_WORKSPACE, KEY_ZONE_SIZES, KEY_ZOOM_PRESETS, KEYS, MarkerColumns, Settings,
};
use crate::snap::SnapSettings;

impl Settings {
    /// Append the remaining non-default settings sections to `out`.
    pub(super) fn push_tail_sections(&self, out: &mut String) {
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
    }
}
