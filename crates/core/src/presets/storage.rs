//! On-disk layout, preset name validation, and atomic file operations.

use std::fs;
use std::path::{Path, PathBuf};

use crate::effects;

use super::RACK;

const EXT: &str = "preset";

fn folder(root: &Path, kind: &str) -> Result<PathBuf, String> {
    if kind != RACK && effects::find(kind).is_none() {
        return Err(format!("no effect named {kind:?}"));
    }
    Ok(root.join(kind))
}

pub(super) fn file(root: &Path, kind: &str, name: &str) -> Result<PathBuf, String> {
    check_name(name)?;
    Ok(folder(root, kind)?.join(format!("{name}.{EXT}")))
}

/// A preset name: 1 to 64 letters, digits, spaces, `-`, `_` or `.`, not starting with `.` or a space.
fn check_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty()
        && name.chars().count() <= 64
        && !name.starts_with(['.', ' '])
        && !name.ends_with(' ')
        && name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'));
    if ok { Ok(()) } else { Err(format!("{name:?} is not a usable preset name (1 to 64 letters, digits, spaces, - _ .)")) }
}

pub(super) fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot make the presets folder: {e}"))?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text).and_then(|()| fs::rename(&tmp, path)).map_err(|e| format!("cannot save the preset: {e}"))
}

pub(super) fn read(path: &Path, name: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { format!("no preset named {name:?}") } else { e.to_string() })
}

pub(super) fn delete(root: &Path, kind: &str, name: &str) -> Result<(), String> {
    let path = file(root, kind, name)?;
    fs::remove_file(&path).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { format!("no preset named {name:?}") } else { e.to_string() })
}

pub(super) fn list(root: &Path, kind: &str) -> Result<Vec<String>, String> {
    let dir = folder(root, kind)?;
    let Ok(rd) = fs::read_dir(&dir) else { return Ok(Vec::new()) };
    let mut names: Vec<String> = rd
        .filter_map(Result::ok)
        .filter_map(|f| {
            let p = f.path();
            (p.extension().is_some_and(|x| x == EXT)).then(|| p.file_stem().map(|s| s.to_string_lossy().into_owned())).flatten()
        })
        .collect();
    names.sort();
    Ok(names)
}
