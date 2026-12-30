//! Playlist playback and control requests, and marker control commands.

use crate::app::*;

impl WaveApp {
    /// Start the playlist from its first item (panel button or control channel).
    pub(in crate::app) fn play_playlist(&mut self) -> Result<(), String> {
        if self.editor.is_none() {
            return Err("no file is open".to_string());
        }
        self.halt_play();
        self.ab_leave_before_for_new_play();
        let Some(editor) = self.editor.as_ref() else { return Err("no file is open".to_string()) };
        let doc = editor.history.current();
        if self.playlist_ui.start(doc.markers(), doc.len_frames()) { Ok(()) } else { Err("the playlist has no range to play".to_string()) }
    }

    /// The `PLAYLIST` control verb (see `control_request`).
    pub(in crate::app) fn control_playlist(&mut self, rest: &str) -> String {
        let Some(editor) = self.editor.as_ref() else { return "ERR no file is open".to_string() };
        if rest.trim() == "play" {
            return match self.play_playlist() {
                Ok(()) => "OK".to_string(),
                Err(e) => format!("ERR {e}"),
            };
        }
        let doc = editor.history.current();
        let (markers, frames) = (doc.markers().clone(), doc.len_frames());
        self.playlist_ui.control(rest, &markers, frames)
    }

    /// The `MARKER` control verb (see `control_request`).
    pub(in crate::app) fn control_marker(&mut self, rest: &str) -> String {
        const USAGE: &str = "ERR MARKER rename <i> <name> | move <i> <frame> | type <i> start|end <time> | select <i> [add] | merge <i> <j> ... | color <i> <n> | desc <i> <text> | info <i>";
        if self.saving.is_some() {
            return "ERR wait for the save to finish".to_string();
        }
        if let Some(list) = rest.strip_prefix("merge ") {
            let Some(editor) = self.editor.as_mut() else { return "ERR no file is open".to_string() };
            let markers = editor.history.current().markers().clone();
            let ids: Option<Vec<u64>> = list.split_whitespace().map(|i| i.parse::<usize>().ok().and_then(|i| markers.id_at(i))).collect();
            return match ids {
                Some(ids) if editor.merge_markers(&ids) => "OK".to_string(),
                Some(_) => "ERR need two or more different markers, and no other marker may already have the merged extent".to_string(),
                None => USAGE.to_string(),
            };
        }
        let mut it = rest.splitn(3, ' ');
        let (verb, index, arg) = (it.next().unwrap_or(""), it.next().and_then(|i| i.parse::<usize>().ok()), it.next().unwrap_or("").trim());
        let Some(editor) = self.editor.as_mut() else { return "ERR no file is open".to_string() };
        let markers = editor.history.current().markers().clone();
        let Some(index) = index else { return USAGE.to_string() };
        let Some(id) = markers.id_at(index) else { return format!("ERR no marker {index} (there are {})", markers.len()) };
        match verb {
            "rename" if !arg.is_empty() => {
                if editor.rename_marker(id, arg) {
                    "OK".to_string()
                } else {
                    "ERR the name is empty or unchanged".to_string()
                }
            }
            "move" => match arg.parse::<u64>() {
                Ok(frame) if editor.move_marker(id, frame) => "OK".to_string(),
                Ok(_) => "ERR the marker would not move (same place, or another marker is there)".to_string(),
                Err(_) => USAGE.to_string(),
            },
            "type" => {
                let (edge, time) = match arg.split_once(' ') {
                    Some(("start", time)) => (Edge::Start, time),
                    Some(("end", time)) => (Edge::End, time),
                    _ => return USAGE.to_string(),
                };
                if commit_typed_extent(editor, id, edge, time) { "OK".to_string() } else { "ERR the typed time was refused".to_string() }
            }
            "color" => match arg.parse::<u8>() {
                Ok(n) if editor.set_marker_color(id, n) => "OK".to_string(),
                Ok(_) => format!("ERR colour is 0 (none) to {}, and must differ from the current one", wavcraft_core::PALETTE.len()),
                Err(_) => USAGE.to_string(),
            },
            "desc" => {
                if editor.set_marker_description(id, arg) {
                    "OK".to_string()
                } else {
                    "ERR the description is unchanged".to_string()
                }
            }
            "info" => {
                markers.iter().nth(index).map_or_else(String::new, |m| format!("OK color={} desc={}", m.color, m.description.replace('\n', " ")))
            }
            "select" if arg.is_empty() || arg == "add" => {
                if let Some(span) = self.markers_ui.click(&markers, index, false, arg == "add") {
                    self.go_to_marker_span(span);
                }
                format!("OK selection={}-{}", self.selection.start(), self.selection.end())
            }
            _ => USAGE.to_string(),
        }
    }
}
