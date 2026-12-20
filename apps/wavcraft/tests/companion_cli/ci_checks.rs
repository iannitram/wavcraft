//! Pull-request CI command helpers and checks for the three required verification scripts.

use yaml_rust2::Yaml;

use super::yaml_helpers::{all_workflows, jobs, steps, text};

/// The command lines of a step's `run`: trimmed, with shell comments, trailing `# ...` and bare
/// `echo`/`printf`/`Write-Host`/`Write-Output` lines (those with no pipe) left out.
pub(super) fn run_lines(step: &Yaml) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text(&step["run"]).lines() {
        let mut line = raw.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if let Some(i) = line.find(" #") {
            line = line[..i].trim_end();
        }
        let lower = line.to_lowercase();
        let printing = ["echo ", "printf ", "write-host ", "write-output "].iter().any(|p| lower.starts_with(p));
        if printing && !line.contains('|') {
            continue;
        }
        out.push(line.to_owned());
    }
    out
}

/// The whitespace-separated words of a line, quotes stripped.
pub(super) fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(|w| w.trim_matches(|c| c == '"' || c == '\'').to_owned()).collect()
}

/// True when the workflow runs on pull requests.
pub(super) fn runs_on_pull_requests(wf: &Yaml) -> bool {
    let on = &wf["on"];
    match on {
        Yaml::String(s) => s == "pull_request",
        Yaml::Array(items) => items.iter().any(|i| text(i) == "pull_request"),
        Yaml::Hash(map) => map.keys().any(|k| text(k) == "pull_request"),
        _ => false,
    }
}

/// The live command lines of every workflow that runs on pull requests, as (file, job, line).
pub(super) fn pull_request_command_lines() -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for (name, wf) in all_workflows() {
        if !runs_on_pull_requests(&wf) {
            continue;
        }
        for (id, job) in jobs(&wf) {
            for step in steps(job) {
                for line in run_lines(step) {
                    out.push((name.clone(), id.clone(), line));
                }
            }
        }
    }
    out
}

/// Assert that a live step in a pull-request workflow runs `program ... script`.
pub(super) fn assert_ci_runs(program: &str, script: &str) {
    let lines = pull_request_command_lines();
    let hit = lines.iter().any(|(_, _, line)| {
        let w = words(line);
        w.iter().any(|x| x == program) && line.contains(script)
    });
    assert!(hit, "no live step of a pull-request workflow runs `{program} ... {script}`; command lines seen:\n{lines:#?}");
}

// ---- The three checks are wired into CI ----

#[test]
fn the_notices_check_is_wired_into_ci() {
    assert_ci_runs("python3", "tools/notices.py --check");
}

#[test]
fn the_abx_test_is_wired_into_ci() {
    assert_ci_runs("node", "--test tools/abx/abx.test.js");
}

#[test]
fn the_panels_doc_lists_tools_check_is_wired_into_ci() {
    assert_ci_runs("bash", "tools/checks/1003-panels-doc-lists-tools.sh");
}
