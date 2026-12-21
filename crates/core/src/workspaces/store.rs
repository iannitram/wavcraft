//! Workspace name validation, file storage, and active workspace management.

mod ops;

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

    /// Name of the workspace currently in use.
    pub fn current(&self) -> &str {
        &self.current
    }

    /// Path on disk for a workspace name, when a config directory is available.
    fn file(&self, name: &str) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(format!("{}.{EXT}", name.to_lowercase().replace(' ', "_"))))
    }

    /// Read and parse a saved workspace file whose stored name matches `name`.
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
}
