//! OS-matrix filtering helpers for `.github/workflows/release.yml` tests.

use yaml_rust2::Yaml;

use super::ci_checks::run_lines;
use super::yaml_helpers::{jobs, joined_strings, steps, text};

/// The OS families of the release, as (name, word in `runs-on`/matrix, words a step `if` uses).
pub(super) const OSES: [(&str, &str, [&str; 2]); 3] =
    [("Linux", "ubuntu-", ["linux", "ubuntu"]), ("macOS", "macos-", ["macos", "darwin"]), ("Windows", "windows-", ["windows", "windows"])];

/// True when a step's `if` does not rule out the OS `os` (an `if` that names no OS, or negates
/// one, keeps it).
pub(super) fn step_applies(step: &Yaml, os: usize) -> bool {
    let cond = text(&step["if"]).to_lowercase();
    if cond.contains('!') {
        return true;
    }
    let named: Vec<usize> = (0..OSES.len()).filter(|&i| OSES[i].2.iter().any(|w| cond.contains(w))).collect();
    named.is_empty() || named.contains(&os)
}

/// The live jobs of `wf` that run on the OS `os` (by `runs-on` or the matrix).
pub(super) fn jobs_on(wf: &Yaml, os: usize) -> Vec<(String, &Yaml)> {
    jobs(wf)
        .into_iter()
        .filter(|(_, job)| {
            let mut s = joined_strings(&job["runs-on"]);
            s.push('\n');
            s.push_str(&joined_strings(&job["strategy"]["matrix"]));
            s.contains(OSES[os].1)
        })
        .collect()
}

/// The live command lines that run on the OS `os`.
pub(super) fn lines_on(wf: &Yaml, os: usize) -> Vec<String> {
    let mut out = Vec::new();
    for (_, job) in jobs_on(wf, os) {
        for step in steps(job) {
            if step_applies(step, os) {
                out.extend(run_lines(step));
            }
        }
    }
    out
}

/// The `with.path` text of every live `actions/upload-artifact` step on the OS `os`.
pub(super) fn uploads_on(wf: &Yaml, os: usize) -> String {
    let mut out = String::new();
    for (_, job) in jobs_on(wf, os) {
        for step in steps(job) {
            if text(&step["uses"]).starts_with("actions/upload-artifact") && step_applies(step, os) {
                out.push_str(&joined_strings(&step["with"]["path"]));
                out.push('\n');
            }
        }
    }
    out
}
