//! Which file a path names, also before it exists, and the rows refused before a batch starts
//! because their output would land on a file the queue still needs.

use std::path::{Component, Path, PathBuf};

use super::{Job, output_name};

/// The path `p` will name once its missing folders are made: links are followed and `..` is taken
/// as the system takes it, one component at a time, so a detour through a folder that does not
/// exist yet ends where the write will.
pub(super) fn real_path(p: &Path) -> PathBuf {
    // `absolute` keeps `..` on Unix and folds it on Windows, as each system does when it opens.
    let whole = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let mut out = PathBuf::new();
    for part in whole.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(name) => {
                out.push(name);
                if let Ok(real) = out.canonicalize() {
                    out = real;
                }
            }
            root => out.push(root),
        }
    }
    out
}

/// What tells two existing files apart: the device and the file number.
#[cfg(unix)]
fn identity(p: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino()))
}

/// What tells two existing files apart: the canonical path, which has the case on disk.
#[cfg(not(unix))]
fn identity(p: &Path) -> Option<PathBuf> {
    p.canonicalize().ok()
}

/// Whether names differing only in case are taken for one file before either exists.
const CASE_BLIND: bool = cfg!(any(target_os = "macos", windows));

/// Do the two [`real_path`]s name the same file? Either may not exist yet.
pub(super) fn same_real(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (identity(a), identity(b)) {
        // The file system decides: case matters on some and not on others.
        (Some(a), Some(b)) => a == b,
        (None, None) => CASE_BLIND && a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase(),
        _ => false,
    }
}

/// Do the two paths name the same file? (The target may not exist yet.)
pub(super) fn same_file(a: &Path, b: &Path) -> bool {
    same_real(&real_path(a), &real_path(b))
}

/// For each row, why it must not run, or `None`: its output is another row's input, which is
/// refused whatever `overwrite` says. A row over its own input is left to the runner's overwrite
/// check, and so is an output an earlier row has made, which only the run can tell.
pub(super) fn refusals(job: &Job) -> Vec<Option<String>> {
    let inputs: Vec<PathBuf> = job.inputs.iter().map(|p| real_path(p)).collect();
    job.inputs
        .iter()
        .enumerate()
        .map(|(row, input)| {
            let target = job.out_dir.join(output_name(&job.pattern, input, row).ok()?);
            let real = real_path(&target);
            let (other, _) = inputs.iter().enumerate().find(|(other, k)| *other != row && same_real(k, &real))?;
            Some(format!("the output {} is the input of row {} in this queue; choose another folder or name pattern", target.display(), other + 1))
        })
        .collect()
}
