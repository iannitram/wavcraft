use std::io;
use std::path::Path;

use super::format::SETTINGS_FILE;

/// The files that are preferences (what a reset puts aside). Custom keyboard shortcuts are kept
/// by a reset, and so are workspaces (the person's work, not preferences).
const PREFERENCE_FILES: [&str; 1] = [SETTINGS_FILE];

/// Reset the preferences in `dir`: `settings.txt` is moved aside as `settings.txt.reset-N`, so
/// the next start uses the default settings. Custom keyboard shortcuts (`shortcuts.txt`) are kept,
/// and so are the workspaces. `N` is the first number for which no preference file has a
/// `.reset-N` yet, so an earlier backup is never overwritten. Returns the names moved (none when
/// there was nothing to move, which is not an error).
pub fn reset_preferences(dir: &Path) -> io::Result<Vec<String>> {
    let present: Vec<&str> = PREFERENCE_FILES.into_iter().filter(|name| dir.join(name).is_file()).collect();
    if present.is_empty() {
        return Ok(Vec::new());
    }
    let n = (1..10_000u32)
        .find(|n| PREFERENCE_FILES.iter().all(|name| !dir.join(backup_name(name, *n)).exists()))
        .ok_or_else(|| io::Error::other("too many earlier reset copies"))?;
    let mut moved: Vec<&str> = Vec::new();
    for name in present {
        if let Err(e) = std::fs::rename(dir.join(name), dir.join(backup_name(name, n))) {
            // Put back what already moved, so a failed reset leaves the preferences as they were.
            for done in moved.iter().rev() {
                let _ = std::fs::rename(dir.join(backup_name(done, n)), dir.join(done));
            }
            return Err(e);
        }
        moved.push(name);
    }
    Ok(moved.into_iter().map(str::to_string).collect())
}

/// The backup of preference file `name` for reset number `n`: `settings.txt.reset-1`.
fn backup_name(name: &str, n: u32) -> String {
    format!("{name}.reset-{n}")
}
