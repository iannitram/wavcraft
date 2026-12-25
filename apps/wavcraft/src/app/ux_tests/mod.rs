//! Menus, toolbar and Podcast face: the design-audit fixes, driven through the real window.
// Test-only here, not on the `mod` line: source-reading tests cut app.rs at its first test attribute.
#![cfg(test)]

mod faces;
mod keys;
mod menu_file;
mod menu_keys;
mod menu_keys_holds;
mod menu_keys_more;
mod menu_low;
mod menu_rows;
mod menu_words;
mod menus;
mod scroll;

use std::path::PathBuf;

use wavcraft_core::{AudioBuffer, Document};

use super::WaveApp;
use super::l5_5_find_tests::{scratch, window};

/// A window of a chosen size, in a scratch folder removed when it ends.
pub(super) struct Win {
    pub app: WaveApp,
    pub size: egui::Vec2,
    dir: PathBuf,
}

impl Drop for Win {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Win {
    /// A 1280 x 800 window with no file open.
    pub fn empty(name: &str) -> Win {
        let dir = scratch(name);
        let app = window(&dir);
        let mut win = Win { app, size: egui::vec2(1280.0, 800.0), dir };
        win.app.ctx.enable_accesskit();
        win.draw();
        win
    }

    /// The same with a second of stereo audio open.
    pub fn with_file(name: &str) -> Win {
        let mut win = Win::empty(name);
        let audio = AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.25; 48_000]; 2] };
        let state = Document::from_buffer(audio).expect("a document").state;
        let ctx = win.app.ctx.clone();
        win.app.add_document(state, &ctx);
        while win.app.rebuilding.is_some() {
            win.app.finish_rebuild();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        win.draw();
        win
    }

    /// One whole frame with these input events.
    pub fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        let ctx = self.app.ctx.clone();
        let mut frame = eframe::Frame::_new_kittest();
        <WaveApp as eframe::App>::logic(&mut self.app, &ctx, &mut frame);
        let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size));
        let input = egui::RawInput { screen_rect, events, ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| <WaveApp as eframe::App>::ui(&mut self.app, ui, &mut frame));
        output.textures_delta.clear();
        output
    }

    /// Frames until queued input is taken and the layout has settled.
    pub fn draw(&mut self) {
        for _ in 0..8 {
            self.frame(Vec::new());
        }
    }

    /// A control line, then the frames that act on it.
    pub fn ask(&mut self, line: &str) -> String {
        let ctx = self.app.ctx.clone();
        let answer = self.app.control_request(line, &ctx);
        self.draw();
        answer
    }

    /// Whether `label` is on screen (`#1 label`: a second time).
    pub fn shows(&mut self, label: &str) -> bool {
        // The first `find` after a quiet spell only asks for the text to be copied.
        self.ask("UI state");
        self.ask(&format!("UI find {label}")).starts_with("OK")
    }

    /// Click the drawn text `label`.
    pub fn click(&mut self, label: &str) {
        self.ask("UI state");
        let answer = self.ask(&format!("UI click {label}"));
        assert!(answer.starts_with("OK"), "{label}: {answer}");
    }

    /// Whether the widget named `label` (`*` at the end: starting with it) is drawn enabled.
    pub fn enabled(&mut self, label: &str) -> bool {
        self.app.ctx.enable_accesskit();
        let output = self.frame(Vec::new());
        let nodes = output.platform_output.accesskit_update.expect("an accessibility tree").nodes;
        let hit = |text: &str| label.strip_suffix('*').map_or(text == label, |start| text.starts_with(start));
        let found = nodes.iter().find(|(_, n)| n.label().or_else(|| n.value()).is_some_and(hit));
        !found.unwrap_or_else(|| panic!("no widget {label:?}")).1.is_disabled()
    }
}
