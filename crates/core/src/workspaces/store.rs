//! Workspace name validation, file storage, and active workspace management.

use super::builtin::{BUILTIN, DEFAULT, builtin_name, builtin_snapshot, is_builtin, same};
use super::snapshot::Snapshot;
use std::path::PathBuf;

/// The longest name, in characters.
pub const MAX_NAME_CHARS: usize = 40;
const EXT: &str = "workspace";

/// A name as it will be kept: spaces tidied; letters, digits, space, `-` and `_` only; not empty,
/// at most [`MAX_NAME_CHARS`] long.
pub fn clean_name(raw: &str) -> Result<String, String> {
    let name = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("give the workspace a name".into());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(format!("a workspace name is at most {MAX_NAME_CHARS} characters"));
    }
    if !name.chars().all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '_') {
        return Err("a workspace name may hold letters, digits, spaces, - and _ only".into());
    }
    Ok(name)
}

/// The saved workspaces and which one is in use.
#[derive(Debug, Clone)]
pub struct Workspaces {
    dir: Option<PathBuf>,
    current: String,
}

impl Workspaces {
    /// `dir` is the folder the files live in (`None`: this system has no config folder, so nothing
    /// can be saved). `current` falls back to [`DEFAULT`] if no such workspace exists.
    pub fn new(dir: Option<PathBuf>, current: &str) -> Workspaces {
        let mut w = Workspaces { dir, current: DEFAULT.to_string() };
        if let Some(name) = w.find(current) {
            w.current = name;
        }
        w
    }

    pub fn current(&self) -> &str {
        &self.current
    }

    fn file(&self, name: &str) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(format!("{}.{EXT}", name.to_lowercase().replace(' ', "_"))))
    }

    fn read(&self, name: &str) -> Option<(String, Snapshot)> {
        let text = std::fs::read_to_string(self.file(name)?).ok()?;
        Snapshot::parse(&text).filter(|(n, _)| same(n, name))
    }

    /// The exact spelling of a workspace by name (any case), if it exists.
    pub fn find(&self, name: &str) -> Option<String> {
        let name = name.trim();
        if let Some(b) = builtin_name(name) {
            return Some(b.to_string());
        }
        self.read(name).map(|(n, _)| n)
    }

    /// The built-in ones first, then the saved ones in alphabetical order.
    pub fn names(&self) -> Vec<String> {
        let mut saved: Vec<String> = match self.dir.as_ref().and_then(|d| std::fs::read_dir(d).ok()) {
            Some(rd) => rd
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == EXT))
                .filter_map(|e| std::fs::read_to_string(e.path()).ok())
                .filter_map(|t| Snapshot::parse(&t).map(|(n, _)| n))
                .filter(|n| !is_builtin(n))
                .collect(),
            None => Vec::new(),
        };
        saved.sort_by_key(|n| n.to_lowercase());
        let mut all: Vec<String> = BUILTIN.iter().map(|b| b.to_string()).collect();
        all.extend(saved);
        all
    }

    /// The `n`th workspace (1 is `Default`) in the order [`Workspaces::names`] lists them: what the
    /// keys `workspace.switch.<n>` switch to.
    pub fn nth(&self, n: usize) -> Option<String> {
        n.checked_sub(1).and_then(|i| self.names().into_iter().nth(i))
    }

    /// What the named workspace holds.
    pub fn snapshot_of(&self, name: &str) -> Result<Snapshot, String> {
        if let Some(b) = builtin_name(name) {
            return Ok(builtin_snapshot(b));
        }
        self.read(name.trim()).map(|(_, s)| s).ok_or_else(|| format!("no workspace named {:?}", name.trim()))
    }

    /// Store `snap` under `name` (replacing a saved workspace of that name) and make it the one in
    /// use. Returns the name as kept.
    pub fn save(&mut self, name: &str, snap: &Snapshot) -> Result<String, String> {
        let name = clean_name(name)?;
        if let Some(b) = builtin_name(&name) {
            return Err(format!("{b} is built in and can't be replaced; pick another name"));
        }
        let Some(file) = self.file(&name) else { return Err("this system has no settings folder, so a workspace can't be saved".into()) };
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

    /// Remove a saved workspace: not [`DEFAULT`], not the one in use.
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
