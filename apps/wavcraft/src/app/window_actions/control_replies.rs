//! Control-channel CONTEXTMENU/TOOLBAR handlers and history byte-cap drop notice polling.

use crate::app::*;

impl WaveApp {
    /// `CONTEXTMENU <editor|ruler|history> list` and `... run <item>`.
    pub(in crate::app) fn control_contextmenu(&mut self, rest: &str, ctx: &egui::Context) -> String {
        let mut it = rest.split_whitespace();
        let (Some(menu), Some(verb)) = (it.next().and_then(Menu::by_name), it.next()) else {
            return "ERR CONTEXTMENU editor|ruler|history list|run <item>".to_string();
        };
        match verb {
            "list" => {
                let items: Vec<String> = menu
                    .entries()
                    .iter()
                    .filter_map(|e| if let Entry::Item(i) = e { Some(format!("{}:{}", i.name, u8::from(self.item_enabled(i)))) } else { None })
                    .collect();
                format!("OK items={}", items.join(","))
            }
            "run" => match it.next().and_then(|n| menus::menu_item(menu, n)) {
                Some(item) => self.run_item_reply(item, ctx),
                None => "ERR no such item in that menu (CONTEXTMENU <menu> list)".to_string(),
            },
            _ => "ERR CONTEXTMENU editor|ruler|history list|run <item>".to_string(),
        }
    }

    /// `TOOLBAR list` (toolbar buttons and the Tools panel) and `TOOLBAR run <item>`.
    pub(in crate::app) fn control_toolbar(&mut self, rest: &str, ctx: &egui::Context) -> String {
        let mut it = rest.split_whitespace();
        match it.next() {
            Some("list") => {
                let items: Vec<String> = menus::toolbar()
                    .iter()
                    .filter_map(|e| if let Entry::Item(i) = e { Some(format!("{}:{}", i.name, u8::from(self.item_enabled(i)))) } else { None })
                    .collect();
                let tools: Vec<String> = menus::TOOLS.iter().map(|t| format!("{}:{}", t.name, u8::from(t.tool.is_some()))).collect();
                let active = menus::TOOLS.iter().find(|t| t.tool == Some(self.tool)).map_or("-", |t| t.name);
                format!("OK items={} tools={} active={active}", items.join(","), tools.join(","))
            }
            Some("run") => match it.next().and_then(menus::toolbar_item) {
                Some(item) => self.run_item_reply(item, ctx),
                None => "ERR no such toolbar item (TOOLBAR list)".to_string(),
            },
            _ => "ERR TOOLBAR list|run <item>".to_string(),
        }
    }

    /// Run a menu or toolbar item for the control channel and format the reply.
    pub(in crate::app) fn run_item_reply(&mut self, item: Item, ctx: &egui::Context) -> String {
        match self.run_item(item, ctx, true) {
            Ok(changed) => format!("OK selection={}-{} changed={}", self.selection.start(), self.selection.end(), u8::from(changed)),
            Err(e) => format!("ERR {e}"),
        }
    }

    /// D5.3: each frame, the steps the byte cap dropped since the last frame put `drop_notice` in
    /// the status bar. The seen count restarts at the count the document has when it first shows
    /// (or the count was lost), so drops from before a switch are not announced again.
    pub(in crate::app) fn check_drop_notice(&mut self) {
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        let now = editor.history.dropped_total() as u64;
        let cap = editor.history.cap_disk_bytes();
        let seen = match self.drop_seen {
            Some((id, seen)) if id == self.doc_id => seen.min(now),
            _ => now,
        };
        if let Some(text) = drop_notice(seen, now, cap) {
            self.notice = Some(text);
        }
        self.drop_seen = Some((self.doc_id, now));
    }
}
