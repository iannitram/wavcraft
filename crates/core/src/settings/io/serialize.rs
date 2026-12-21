//! Serializing `Settings` into `settings.txt` text.

mod sections;

use crate::settings::cli_kv::{hex_encode, needs_hex, path_to_native};
use crate::settings::schema::{
    DEFAULT_CUT_JOIN_MS, DEFAULT_EDGE_MS, KEY_CUT_JOIN, KEY_EDGE, KEY_HIDDEN_PANELS, KEY_INPUT, KEY_LANGUAGE, KEY_OUTPUT, KEY_RECORDINGS_FOLDER,
    KEY_RIGHT_CLICK, KEY_SESSION_FOLDER, KEY_SESSION_FOLDER_HEX, KEY_SPECTRAL_VIEW, KEY_STATUS_FIELDS, KEY_SYNC_PLAYHEAD, KEY_SYNC_SELECTION,
    KEY_SYNC_ZOOM, KEY_TEMPO, KEY_TIME_DISPLAY, KEY_WHEEL_ZOOM, Settings,
};
use crate::statusbar::StatusFields;

impl Settings {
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
        self.push_tail_sections(&mut out);
        out
    }
}
