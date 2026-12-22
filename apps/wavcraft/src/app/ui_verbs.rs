//! Routes the `UI` control line: the driver plugin, and the two dialogs that need the app.

use std::path::PathBuf;

use super::ui_driver::UiDriver;
use super::{RawDialog, WaveApp};

impl WaveApp {
    /// Answer `UI …` (see `ui_driver`). The driver is added on first use, so a run that never
    /// asks has none.
    pub(super) fn control_ui(&mut self, rest: &str, ctx: &egui::Context) -> String {
        if let Some(path) = rest.strip_prefix("open rawimport ") {
            let path = PathBuf::from(path.trim());
            if !path.is_file() {
                return "ERR UI open rawimport <file>".to_string();
            }
            self.raw_import = Some(RawDialog::new(path));
            ctx.request_repaint();
            return "OK".to_string();
        }
        // The download prompt only comes up by itself in a build with the `whisper` feature.
        if rest == "open speechmodel" {
            self.transcript_confirm = Some(true);
            ctx.request_repaint();
            return "OK".to_string();
        }
        ctx.add_plugin(UiDriver::default());
        ctx.with_plugin(|driver: &mut UiDriver| driver.command(ctx, rest)).unwrap_or_else(|| "ERR UI is not available".to_string())
    }
}
