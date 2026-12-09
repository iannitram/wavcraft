//! Records the commit the app was built from, for `WAVCRAFT_COMMIT` (`--version`, the About window,
//! the craft-log startup line and the `ABOUT` control answer).
//!
//! Reads `.git` directly (HEAD, the ref it points at, `packed-refs`), because builds run in
//! containers and sandboxes without a `git` program. A worktree's `.git` file is followed to its
//! git directory; the refs live in the common directory. Anything missing reads as "unknown"; the
//! build never fails over it. The pattern is `crates/craft-log/build.rs`, with a 7-char hash.

use std::path::{Path, PathBuf};

fn main() {
    let manifest = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from).unwrap_or_default();
    let (commit, watched) = commit(&manifest);
    // A path that does not exist would make cargo rerun this at every build.
    for p in watched.iter().filter(|p| p.exists()) {
        println!("cargo:rerun-if-changed={}", p.display());
    }
    println!("cargo:rustc-env=WAVCRAFT_COMMIT={commit}");
}

/// The working tree's root for the repository holding `start`, its git directory, and the common
/// directory (they differ for a worktree: refs live in the common one, the index in its own).
fn git_dirs(start: &Path) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        let dot = d.join(".git");
        if dot.is_dir() {
            return Some((d.to_path_buf(), dot.clone(), dot));
        }
        if dot.is_file() {
            let text = std::fs::read_to_string(&dot).ok()?;
            let gitdir = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim();
            let gitdir = d.join(gitdir);
            let common = std::fs::read_to_string(gitdir.join("commondir")).ok().map(|c| gitdir.join(c.trim())).unwrap_or_else(|| gitdir.clone());
            return Some((d.to_path_buf(), gitdir, common));
        }
        dir = d.parent();
    }
    None
}

/// The current commit's short hash and the files worth watching for a change.
fn commit(manifest: &Path) -> (String, Vec<PathBuf>) {
    let Some((_, gitdir, common)) = git_dirs(manifest) else { return ("unknown".into(), Vec::new()) };
    let head_path = gitdir.join("HEAD");
    let mut watched = vec![head_path.clone()];
    let Ok(head) = std::fs::read_to_string(&head_path) else { return ("unknown".into(), watched) };
    let head = head.trim();
    let Some(refname) = head.strip_prefix("ref:").map(str::trim) else {
        return (short(head), watched);
    };
    let loose = common.join(refname);
    watched.push(loose.clone());
    watched.push(common.join("packed-refs"));
    if let Ok(sha) = std::fs::read_to_string(&loose) {
        return (short(sha.trim()), watched);
    }
    let packed = std::fs::read_to_string(common.join("packed-refs")).unwrap_or_default();
    let sha = packed.lines().find_map(|l| l.strip_suffix(refname).map(str::trim)).unwrap_or("unknown");
    (short(sha), watched)
}

fn short(sha: &str) -> String {
    if sha.len() >= 7 && sha.bytes().all(|b| b.is_ascii_hexdigit()) { sha[..7].to_owned() } else { "unknown".into() }
}
