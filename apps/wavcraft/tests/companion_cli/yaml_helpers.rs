//! Shared YAML loading and live-node traversal helpers for workflow tests.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use yaml_rust2::{Yaml, YamlLoader};

/// Path to the `apps/wavcraft` crate manifest directory.
pub(super) fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Read a file relative to the crate manifest directory.
pub(super) fn read(rel: &str) -> String {
    let path = manifest_dir().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The workflow file `.github/workflows/<name>`, parsed.
pub(super) fn workflow(name: &str) -> Yaml {
    let text = read(&format!("../../.github/workflows/{name}"));
    let mut docs = YamlLoader::load_from_str(&text).unwrap_or_else(|e| panic!("{name} is not valid YAML: {e}"));
    assert_eq!(docs.len(), 1, "{name} should hold exactly one YAML document");
    docs.remove(0)
}

/// Every workflow under `.github/workflows`, as (file name, parsed document).
pub(super) fn all_workflows() -> Vec<(String, Yaml)> {
    let dir = manifest_dir().join("../../.github/workflows");
    let entries = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display()));
    let mut out = Vec::new();
    for entry in entries {
        let path = entry.expect("workflow entry").path();
        let is_yaml = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e == "yml" || e == "yaml");
        if is_yaml {
            let name = path.file_name().and_then(|n| n.to_str()).expect("utf-8 file name").to_owned();
            let doc = workflow(&name);
            out.push((name, doc));
        }
    }
    out
}

/// A string value, or "" for anything else.
pub(super) fn text(node: &Yaml) -> &str {
    node.as_str().unwrap_or("")
}

/// Every string scalar under `node`, keys and values, depth first.
pub(super) fn strings(node: &Yaml, out: &mut Vec<String>) {
    match node {
        Yaml::String(s) => out.push(s.clone()),
        Yaml::Array(items) => items.iter().for_each(|item| strings(item, out)),
        Yaml::Hash(map) => {
            for (key, value) in map {
                strings(key, out);
                strings(value, out);
            }
        }
        _ => {}
    }
}

/// Join all string scalars under `node` with newlines.
pub(super) fn joined_strings(node: &Yaml) -> String {
    let mut out = Vec::new();
    strings(node, &mut out);
    out.join("\n")
}

/// False for a job or step that can never run or whose failure is ignored.
pub(super) fn live(node: &Yaml) -> bool {
    let cond = &node["if"];
    let dead_if = match cond {
        Yaml::Boolean(false) => true,
        Yaml::String(s) => {
            let squashed: String = s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
            squashed == "false" || squashed == "${{false}}"
        }
        _ => false,
    };
    let ignored = matches!(node["continue-on-error"], Yaml::Boolean(true));
    !dead_if && !ignored
}

/// The live jobs of a workflow, as (job id, job).
pub(super) fn jobs(wf: &Yaml) -> Vec<(String, &Yaml)> {
    let map = wf["jobs"].as_hash().expect("the workflow has a `jobs` mapping");
    map.iter().filter(|(_, job)| live(job)).map(|(id, job)| (text(id).to_owned(), job)).collect()
}

/// The live steps of a job.
pub(super) fn steps(job: &Yaml) -> Vec<&Yaml> {
    job["steps"].as_vec().map(|v| v.iter().filter(|s| live(s)).collect()).unwrap_or_default()
}
