//! Workspace persistence, switching, deletion, and status reporting operations.

use std::path::PathBuf;

use super::super::builtin::{builtin_name, same};
use super::super::snapshot::Snapshot;
use super::{Workspaces, clean_name};

impl Workspaces {
    /// Store `snap` under `name` (replacing a saved workspace of that name) and make it the one in
    /// use. Returns the name as kept.
    pub fn save(&mut self, name: &str, snap: &Snapshot) -> Result<String, String> {
        let name = clean_name(name)?;
        if let Some(b) = builtin_name(&name) {
            return Err(format!("{b} is built in and can't be replaced; pick another name"));
        }
        let Some(file) = self.file(&name) else {
            return Err("this system has no settings folder, so a workspace can't be saved".into());
        };
        // A different spelling of an existing name replaces it under the new spelling.
        std::fs::create_dir_all(file.parent().unwrap_or(&PathBuf::new())).map_err(|e| format!("could not make the workspaces folder: {e}"))?;
        let tmp = file.with_extension("workspace.new");
        std::fs::write(&tmp, snap.to_text(&name))
            .and_then(|()| std::fs::rename(&tmp, &file))
            .map_err(|e| format!("could not save the workspace: {e}"))?;
        self.current = name.clone();
        Ok(name)
    }

    /// Make a workspace the one in use and return its layout.
    pub fn switch(&mut self, name: &str) -> Result<Snapshot, String> {
        let found = self.find(name).ok_or_else(|| format!("no workspace named {:?}", name.trim()))?;
        let snap = self.snapshot_of(&found)?;
        self.current = found;
        Ok(snap)
    }

    /// The saved layout of `name`, or of the one in use when `None`; that workspace becomes the one in use.
    pub fn reset(&mut self, name: Option<&str>) -> Result<Snapshot, String> {
        match name.map(str::trim).filter(|n| !n.is_empty()) {
            Some(n) => self.switch(n),
            None => {
                let cur = self.current.clone();
                self.switch(&cur)
            }
        }
    }

    /// Remove a saved workspace: not `DEFAULT`, not the one in use.
    pub fn delete(&mut self, name: &str) -> Result<(), String> {
        let name = name.trim();
        if let Some(b) = builtin_name(name) {
            return Err(format!("{b} is built in and can't be deleted"));
        }
        let found = self.find(name).ok_or_else(|| format!("no workspace named {name:?}"))?;
        if same(&found, &self.current) {
            return Err(format!("{found:?} is the workspace in use; switch to another one first"));
        }
        let file = self.file(&found).ok_or("no settings folder")?;
        std::fs::remove_file(file).map_err(|e| format!("could not delete the workspace: {e}"))
    }

    /// Whether the layout now differs from the saved state of the workspace in use.
    pub fn is_modified(&self, now: &Snapshot) -> bool {
        self.snapshot_of(&self.current).map_or(true, |saved| saved != *now)
    }

    /// For the control channel: `current=<name> modified=0|1 workspaces=<a>,<b>` (names are listed
    /// with `|` between them, since a name may hold spaces).
    pub fn report(&self, now: &Snapshot) -> String {
        format!(
            "current={} modified={} workspaces={}",
            self.current.replace(' ', "_"),
            u8::from(self.is_modified(now)),
            self.names().join("|").replace(' ', "_")
        )
    }
}
