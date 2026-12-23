//! Rows refused before a batch starts, because their output would land on a file the queue
//! still needs or on another row's output.

use std::path::{Path, PathBuf};

use super::{Job, output_name};

/// The real path of `p`, or of its folder with its name when it does not exist yet, in lower
/// case: names that differ only in case are one file on macOS and Windows.
fn key(p: &Path) -> Option<String> {
    let real: PathBuf = match p.canonicalize() {
        Ok(c) => c,
        Err(_) => p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(".")).canonicalize().ok()?.join(p.file_name()?),
    };
    Some(real.to_string_lossy().to_lowercase())
}

/// Do the two paths name the same file? (The target may not exist yet.)
pub(super) fn same_file(a: &Path, b: &Path) -> bool {
    key(a).is_some_and(|a| key(b).is_some_and(|b| a == b))
}

/// For each row, why it must not run, or `None`. Refused whatever `overwrite` says: an output on
/// another row's input, and an output an earlier row already makes. A row over its own input is
/// left to the runner's overwrite check.
pub(super) fn refusals(job: &Job) -> Vec<Option<String>> {
    let inputs: Vec<Option<String>> = job.inputs.iter().map(|p| key(p)).collect();
    let mut claimed: Vec<(String, usize)> = Vec::new();
    job.inputs
        .iter()
        .enumerate()
        .map(|(row, input)| {
            let target = job.out_dir.join(output_name(&job.pattern, input, row).ok()?);
            // A folder not made yet has no real path; its targets are compared as written.
            let id = key(&target).unwrap_or_else(|| target.to_string_lossy().to_lowercase());
            let queued = inputs.iter().enumerate().find(|(other, k)| *other != row && k.as_deref() == Some(id.as_str()));
            if let Some((other, _)) = queued {
                return Some(format!(
                    "the output {} is the input of row {} in this queue; choose another folder or name pattern",
                    target.display(),
                    other + 1
                ));
            }
            if let Some((_, first)) = claimed.iter().find(|(k, _)| *k == id) {
                return Some(format!("row {} already makes {}; use {{n}} in the name pattern", first + 1, target.display()));
            }
            claimed.push((id, row));
            None
        })
        .collect()
}
