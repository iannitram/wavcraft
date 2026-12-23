//! Which file a path names, also before it exists, and the rows refused before a batch starts
//! because their output would land on a file the queue still needs.

use std::collections::HashMap;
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
type Identity = (u64, u64);
/// What tells two existing files apart: the canonical path, which has the case on disk.
#[cfg(not(unix))]
type Identity = PathBuf;

/// The identity of the file at `p`, or `None` when there is none.
fn identity(p: &Path) -> Option<Identity> {
    #[cfg(test)]
    tests::LOOKUPS.with(|n| n.set(n.get() + 1));
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino()))
    }
    #[cfg(not(unix))]
    {
        p.canonicalize().ok()
    }
}

/// Whether names differing only in case are taken for one file before either exists.
const CASE_BLIND: bool = cfg!(any(target_os = "macos", windows));

/// The form of `p` under which two files that do not exist yet count as one.
fn folded(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

/// Files by row, each looked up on disk once, so that asking which row holds a file does not
/// cost a look at every row.
#[derive(Default)]
pub(super) struct Files {
    by_path: HashMap<PathBuf, Vec<usize>>,
    by_identity: HashMap<Identity, Vec<usize>>,
    /// Files that did not exist when added, on a system that is case-blind by default.
    by_folded: HashMap<String, Vec<usize>>,
}

impl Files {
    /// Remember that row `row` holds the file at the [`real_path`] `real`.
    pub(super) fn add(&mut self, real: PathBuf, row: usize) {
        match identity(&real) {
            // The file system decides: case matters on some and not on others.
            Some(id) => self.by_identity.entry(id).or_default().push(row),
            None if CASE_BLIND => self.by_folded.entry(folded(&real)).or_default().push(row),
            None => {}
        }
        self.by_path.entry(real).or_default().push(row);
    }

    /// The first row but `skip` that holds the file the [`real_path`] `real` names.
    pub(super) fn row_of(&self, real: &Path, skip: usize) -> Option<usize> {
        let other = |rows: Option<&Vec<usize>>| rows.and_then(|rows| rows.iter().copied().find(|row| *row != skip));
        let named = other(self.by_path.get(real));
        let same = match identity(real) {
            Some(id) => other(self.by_identity.get(&id)),
            None if CASE_BLIND => other(self.by_folded.get(&folded(real))),
            None => None,
        };
        named.into_iter().chain(same).min()
    }
}

/// Do the two paths name the same file? (The target may not exist yet.)
pub(super) fn same_file(a: &Path, b: &Path) -> bool {
    let mut one = Files::default();
    one.add(real_path(a), 0);
    one.row_of(&real_path(b), usize::MAX).is_some()
}

/// For each row, why it must not run, or `None`: its output is another row's input, which is
/// refused whatever `overwrite` says. A row over its own input is left to the runner's overwrite
/// check, and so is an output an earlier row has made, which only the run can tell.
pub(super) fn refusals(job: &Job) -> Vec<Option<String>> {
    let mut inputs = Files::default();
    for (row, input) in job.inputs.iter().enumerate() {
        inputs.add(real_path(input), row);
    }
    job.inputs
        .iter()
        .enumerate()
        .map(|(row, input)| {
            let target = job.out_dir.join(output_name(&job.pattern, input, row).ok()?);
            let other = inputs.row_of(&real_path(&target), row)?;
            Some(format!("the output {} is the input of row {} in this queue; choose another folder or name pattern", target.display(), other + 1))
        })
        .collect()
}

#[cfg(test)]
mod tests;
