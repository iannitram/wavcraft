use std::io;
use std::path::Path;

use crate::capped_read::read_capped;
use crate::settings::Settings;

use super::format::{Bundle, MAX_BUNDLE_BYTES, SETTINGS_FILE, is_bundle_name};

/// Write the bundle of the settings in `dir` to `path` (replacing the file whole).
pub fn export(dir: &Path, path: &Path) -> io::Result<()> {
    let text = Bundle::collect(dir)?.to_text();
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp-export");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

/// Read the bundle at `path` and check it; nothing is changed.
pub fn read_checked(path: &Path) -> Result<Bundle, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    if meta.len() > MAX_BUNDLE_BYTES as u64 {
        return Err("the file is too large to be a settings file".into());
    }
    // The size above is only what the file system reports (a device reports none), so the read
    // itself stops at the largest bundle there can be.
    let bytes = read_capped(path, MAX_BUNDLE_BYTES as u64).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    let text = String::from_utf8(bytes).map_err(|_| "the file is not text, so it is not a settings file".to_string())?;
    Bundle::parse(&text)
}

/// Check the bundle at `path`, then replace the settings in `dir` with it. Every old file the
/// bundle replaces stays beside the new one as `<name>.old`. Returns the names written. If the
/// bundle fails a check, or a write fails, the settings are as they were (a failure part-way
/// through puts the files already moved back).
pub fn import(dir: &Path, path: &Path) -> Result<Vec<String>, String> {
    let bundle = read_checked(path)?;
    apply(dir, &bundle)
}

/// Write a checked [`Bundle`] into `dir`; see [`import`].
pub fn apply(dir: &Path, bundle: &Bundle) -> Result<Vec<String>, String> {
    // Check again: `apply` may be handed a Bundle built by hand.
    if let Some(bad) = bundle.files.keys().find(|n| !is_bundle_name(n)) {
        return Err(format!("{bad:?} is not a settings file WavCraft keeps"));
    }
    let settings = bundle.files.get(SETTINGS_FILE).ok_or("there is no settings.txt in it")?;
    Settings::validate(settings).map_err(|e| format!("settings.txt: {e}"))?;
    let fail = |what: &str, e: io::Error| format!("{what}: {e}");
    // 1. Stage every new file beside its target.
    let mut staged: Vec<(std::path::PathBuf, std::path::PathBuf)> = Vec::new();
    let cleanup = |staged: &[(std::path::PathBuf, std::path::PathBuf)]| {
        for (tmp, _) in staged {
            let _ = std::fs::remove_file(tmp);
        }
    };
    for (name, text) in &bundle.files {
        let target = dir.join(name);
        let tmp = target.with_file_name(format!("{}.new", target.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()));
        let r = target.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&tmp, text));
        if let Err(e) = r {
            cleanup(&staged);
            let _ = std::fs::remove_file(&tmp);
            return Err(fail(&format!("could not write {name}"), e));
        }
        staged.push((tmp, target));
    }
    // 2. Put each old file aside and move the new one in; undo on a failure.
    let mut moved: Vec<(std::path::PathBuf, Option<std::path::PathBuf>)> = Vec::new();
    for (tmp, target) in &staged {
        let old = old_path(target);
        let had = target.exists();
        let step = (|| -> io::Result<()> {
            if had {
                std::fs::copy(target, &old)?;
            }
            std::fs::rename(tmp, target)
        })();
        match step {
            Ok(()) => moved.push((target.clone(), had.then_some(old))),
            Err(e) => {
                for (t, old) in moved.iter().rev() {
                    match old {
                        Some(o) => {
                            let _ = std::fs::copy(o, t);
                        }
                        None => {
                            let _ = std::fs::remove_file(t);
                        }
                    }
                }
                cleanup(&staged);
                return Err(fail(&format!("could not replace {}", target.display()), e));
            }
        }
    }
    Ok(bundle.files.keys().cloned().collect())
}

fn old_path(path: &Path) -> std::path::PathBuf {
    path.with_file_name(format!("{}.old", path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()))
}
