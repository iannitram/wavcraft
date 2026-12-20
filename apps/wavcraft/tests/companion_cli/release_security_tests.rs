//! Trigger, permission, secret, and action-allowlist tests for `release.yml`.

use super::ci_checks::{run_lines, runs_on_pull_requests};
use super::yaml_helpers::{jobs, joined_strings, steps, text, workflow};

#[test]
fn release_yml_runs_on_v_tags_and_as_a_dry_run_on_pull_requests_only() {
    let wf = workflow("release.yml");
    let on = wf["on"].as_hash().expect("release.yml's `on` is a mapping");
    for key in on.keys() {
        let key = text(key);
        assert!(["push", "pull_request", "workflow_dispatch"].contains(&key), "release.yml must not run on `{key}`");
    }
    assert!(runs_on_pull_requests(&wf), "release.yml has no pull_request trigger, so its CI run on the PR cannot be green");
    let push = &wf["on"]["push"];
    let tags: Vec<&str> = push["tags"].as_vec().map(|v| v.iter().map(text).collect()).unwrap_or_default();
    assert!(tags.iter().any(|t| t.starts_with('v')), "release.yml's push trigger has no `v*` tag pattern: {tags:?}");
    let branches: Vec<&str> = push["branches"].as_vec().map(|v| v.iter().map(text).collect()).unwrap_or_default();
    assert!(branches.iter().all(|b| *b == "main"), "release.yml's push trigger may name only the main branch: {branches:?}");
}

#[test]
fn release_yml_is_read_only_except_tag_gated_jobs_in_the_release_environment() {
    let wf = workflow("release.yml");
    let top = &wf["permissions"];
    assert_eq!(text(&top["contents"]), "read", "release.yml's top-level permissions must be `contents: read`");
    assert!(!joined_strings(top).contains("write"), "release.yml's top-level permissions must grant no write");
    for (id, job) in jobs(&wf) {
        let perms = joined_strings(&job["permissions"]);
        let publishes =
            steps(job).iter().any(|s| text(&s["uses"]).contains("action-gh-release") || run_lines(s).iter().any(|l| l.contains("gh release")));
        if !perms.contains("write") && !publishes {
            continue;
        }
        let cond: String = text(&job["if"]).chars().filter(|c| !c.is_whitespace()).collect::<String>().replace('"', "'");
        assert!(
            cond.contains("startsWith(github.ref,'refs/tags/')") || cond.contains("github.ref_type=='tag'"),
            "job `{id}` writes or publishes, so its `if` must limit it to tag pushes; it is {:?}",
            text(&job["if"])
        );
        let env = format!("{}{}", text(&job["environment"]), text(&job["environment"]["name"]));
        assert!(env.contains("release"), "job `{id}` writes or publishes, so it must run in the `release` environment");
    }
}

#[test]
fn release_yml_reads_no_secret_but_the_github_token() {
    let all = joined_strings(&workflow("release.yml"));
    let mut rest = all.as_str();
    while let Some(i) = rest.find("secrets.") {
        let after = &rest[i + "secrets.".len()..];
        let name: String = after.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        assert_eq!(name, "GITHUB_TOKEN", "release.yml reads the secret {name}, which this repository does not have");
        rest = after;
    }
}

#[test]
fn release_yml_uses_only_the_named_actions() {
    let wf = workflow("release.yml");
    let allowed = ["actions/checkout@", "dtolnay/rust-toolchain@", "Swatinem/rust-cache@", "actions/upload-artifact@", "actions/download-artifact@"];
    for (id, job) in jobs(&wf) {
        for step in steps(job) {
            let uses = text(&step["uses"]);
            if !uses.is_empty() {
                assert!(allowed.iter().any(|a| uses.starts_with(a)), "job `{id}` uses `{uses}`, which is not one of {allowed:?}");
            }
        }
    }
}
