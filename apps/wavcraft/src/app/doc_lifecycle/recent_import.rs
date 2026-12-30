//! Recent files list persistence/opening and Files panel import flow.

use crate::app::*;

impl WaveApp {
    /// `path` was opened: it goes to the front of Open Recent, and the list is kept.
    pub(in crate::app) fn note_recent(&mut self, path: &Path) {
        if path.as_os_str().is_empty() {
            return;
        }
        self.recent.push(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()));
        self.save_recent();
    }

    /// Persist the recent files list to disk.
    pub(in crate::app) fn save_recent(&self) {
        if let Some(file) = &self.recent_path
            && let Err(e) = self.recent.save(file)
        {
            log::warn!(target: "wavcraft", "could not save the recent files list {}: {e}", file.display());
        }
    }

    /// File › Open Recent › entry `i`. A file that is gone is taken off the list instead, and
    /// the error says so.
    pub(in crate::app) fn open_recent(&mut self, i: usize) -> Result<PathBuf, String> {
        let Some(path) = self.recent.paths().get(i).cloned() else { return Err(format!("no recent file {i}")) };
        if !path.is_file() {
            self.recent.remove(i);
            self.save_recent();
            return Err(format!("{} is missing, so it was removed from Open Recent", path.display()));
        }
        if let Some(why) = self.open_blocked_for(std::slice::from_ref(&path)) {
            return Err(why);
        }
        let ctx = self.ctx.clone();
        self.open(path.clone(), &ctx);
        Ok(path)
    }

    /// File › Import › File…: add `path` to the Files panel. Only its header is read: it is not
    /// made current, the editor is left on whatever it shows, and no session store is made until
    /// the row is first made current.
    pub(in crate::app) fn import_file(&mut self, path: PathBuf) -> Result<(), String> {
        let path = std::path::absolute(&path).unwrap_or(path);
        if !path.is_file() {
            return Err(format!("{} is not a file", path.display()));
        }
        let open_here = std::iter::once(&self.doc_path).chain(self.docs.parked().iter().map(|s| &s.doc_path));
        if open_here.chain(self.imports.iter().map(|i| &i.path)).any(|p| same_file(p, &path)) {
            return Err(format!("{} is already in the Files panel", path.display()));
        }
        let info = probe::probe(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        self.notice = Some(format!("Imported {} (it opens when you select it in the Files panel)", path_name(&path)));
        self.error = None;
        self.imports.push(Import { path, info });
        Ok(())
    }

    /// File › Import › File…, asking which files.
    pub(in crate::app) fn pick_import(&mut self) {
        let picked =
            rfd::FileDialog::new().add_filter("Audio", &["wav", "wave", "bwf", "aif", "aiff", "flac", "mp3", "ogg", "m4a", "caf"]).pick_files();
        for path in picked.unwrap_or_default() {
            if let Err(e) = self.import_file(path) {
                self.error = Some(e);
            }
        }
    }

    /// Open the imported file `k` (the open runs in the background, as File › Open does).
    pub(in crate::app) fn open_import(&mut self, k: usize) -> Result<(), String> {
        if k >= self.imports.len() {
            return Err(format!("no imported file {k}"));
        }
        if let Some(why) = self.open_blocked() {
            return Err(why);
        }
        let imp = self.imports.remove(k);
        let ctx = self.ctx.clone();
        self.open(imp.path, &ctx);
        Ok(())
    }

    /// Make Files panel row document `i` current: an open document is switched to, an imported
    /// file starts opening. `Some(i)` when `i` is now current, `None` while an import opens.
    pub(in crate::app) fn activate_row(&mut self, i: usize) -> Result<Option<usize>, String> {
        let open = self.docs.len(self.editor.is_some());
        if i >= open {
            return self.open_import(i - open).map(|()| None);
        }
        self.switch_doc(i).map(|()| Some(i))
    }
}
