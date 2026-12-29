//! Session creation, opening, saving, and lifecycle dialogs on `MtView`.

use std::path::PathBuf;

use wavcraft_core::{session_file, sesx};

use super::super::state::{MtView, NewDialog};

mod session_ops;

/// Show the save dialog; `None` when the user cancels it.
#[cfg(not(test))]
fn ask_save_path(dialog: rfd::FileDialog) -> Option<PathBuf> {
    dialog.save_file()
}

/// Tests have nobody to answer a dialog: it is always cancelled.
#[cfg(test)]
fn ask_save_path(_: rfd::FileDialog) -> Option<PathBuf> {
    None
}

impl MtView {
    /// Open the New Multitrack Session dialog (as Audition's: the name starts empty, OK waits for one,
    /// and the folder, rate, depth and mix start as last time).
    pub fn open_dialog(&mut self) {
        let opened_on = self.current_mark();
        // Already up (the prompt was answered over it): what was typed stays.
        if let Some(d) = &mut self.dialog {
            d.opened_on = opened_on;
            return;
        }
        let folder = self
            .last_new_folder
            .clone()
            .or_else(|| dirs::document_dir().map(|d| d.join("WavCraft")))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (rate, bits, five_one) = self.last_new_format;
        self.dialog = Some(NewDialog { name: String::new(), folder, rate, bits, five_one, focus_name: true, opened_on });
        self.message = None;
    }

    /// File › Save Session (`as_new` false: to the file it came from, asking only when it has none)
    /// or Save Session As…; supports `.wcsession` and `.sesx`. Returns whether it was written.
    pub fn save_session_dialog(&mut self, as_new: bool) -> bool {
        let Some(mt) = &mut self.mt else { return false };
        let target = match (&mt.file, as_new) {
            (Some(f), false) => f.clone(),
            _ => {
                let is_sesx = mt.file.as_ref().is_some_and(|f| sesx::is_sesx_path(f));
                let default_ext = if is_sesx { sesx::SESX_EXTENSION } else { session_file::EXTENSION };
                let mut dlg = rfd::FileDialog::new();
                if is_sesx {
                    dlg = dlg.add_filter("SESX session", &[sesx::SESX_EXTENSION]).add_filter("WavCraft session", &[session_file::EXTENSION]);
                } else {
                    dlg = dlg.add_filter("WavCraft session", &[session_file::EXTENSION]).add_filter("SESX session", &[sesx::SESX_EXTENSION]);
                }
                dlg = dlg.set_file_name(format!("{}.{default_ext}", mt.name()));
                if let Some(dir) = mt.file.as_ref().and_then(|f| f.parent()) {
                    dlg = dlg.set_directory(dir);
                }
                match ask_save_path(dlg) {
                    Some(p) => p,
                    None => return false,
                }
            }
        };
        match mt.save_to(&target) {
            Ok(_) => {
                self.message = None;
                self.mark_saved();
                true
            }
            Err(e) => {
                self.message = Some(format!("Could not save the session: {e}"));
                false
            }
        }
    }

    /// The File › Open Session… file dialog (supports `.sesx` and `.wcsession`).
    pub fn pick_session_file() -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("Multitrack sessions", &[sesx::SESX_EXTENSION, session_file::EXTENSION])
            .add_filter("SESX session", &[sesx::SESX_EXTENSION])
            .add_filter("WavCraft session", &[session_file::EXTENSION])
            .pick_file()
    }

    /// Open Session… from the empty Multitrack Editor (no session to lose).
    pub fn open_session_dialog(&mut self) -> Option<PathBuf> {
        let p = Self::pick_session_file()?;
        self.open_session(&p).ok()?;
        Some(p)
    }
}
