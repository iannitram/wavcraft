//! L1.18 (locked): the app forwards the `whisper` feature and CI builds, lints and tests with it,
//! and the worker's no-engine text is user-facing. Plain-text scans of committed files, so the
//! tests run without a GPU, network, audio device, display or the whisper model.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

const APP_MANIFEST: &str = include_str!("../Cargo.toml");
const CHECK_WORKFLOW: &str = include_str!("../../../.github/workflows/check.yml");
const TRANSCRIPT_RUN: [&str; 4] = [
    include_str!("../src/transcript_run/mod.rs"),
    include_str!("../src/transcript_run/engine.rs"),
    include_str!("../src/transcript_run/worker/mod.rs"),
    include_str!("../src/transcript_run/worker/download.rs"),
];

/// The trimmed manifest line whose key is `prefix` (the first one).
fn manifest_line(prefix: &str) -> Option<&'static str> {
    APP_MANIFEST.lines().map(str::trim).find(|line| line.starts_with(prefix))
}

/// The `[features]` block of the app manifest, ending at the next table header.
fn features_block() -> &'static str {
    let start = APP_MANIFEST.find("[features]").expect("apps/wavcraft/Cargo.toml has no [features] table");
    let rest = &APP_MANIFEST[start..];
    let end = rest[1..].find("\n[").map_or(rest.len(), |i| i + 1);
    &rest[..end]
}

#[test]
fn the_app_forwards_the_whisper_feature_to_core() {
    // Catches: no feature added (the root cause L1.18 fixes) and a feature that does not reach
    // wavcraft-core (for example `whisper = []`).
    let block = features_block();
    let line = block.lines().map(str::trim).find(|line| line.starts_with("whisper ="));
    assert_eq!(line, Some("whisper = [\"wavcraft-core/whisper\"]"));
}

// guard: already true - the manifest already has full-ui; this keeps it when whisper is added
#[test]
fn the_manifest_keeps_the_feature_it_already_had() {
    // Catches: the whisper line replacing `full-ui` instead of joining it.
    assert_eq!(manifest_line("full-ui ="), Some("full-ui = []"));
}

/// The YAML job named `name` (a key at exactly two spaces indentation), ending at the next job.
fn job_block<'a>(yaml: &'a str, name: &str) -> &'a str {
    let header = format!("  {name}:");
    let mut start = None;
    let mut end = yaml.len();
    let mut offset = 0;
    for line in yaml.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\n', '\r']);
        if start.is_some() && is_job_header(trimmed) {
            end = offset;
            break;
        }
        if start.is_none() && trimmed == header {
            start = Some(offset + line.len());
        }
        offset += line.len();
    }
    let start = start.unwrap_or_else(|| panic!("check.yml has no job named {name}"));
    &yaml[start..end]
}

/// A line like `  clippy:` (exactly two spaces, then a name of word characters and dashes).
fn is_job_header(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("  ") else {
        return false;
    };
    if rest.starts_with(' ') {
        return false;
    }
    let Some(name) = rest.strip_suffix(':') else {
        return false;
    };
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Whether a job has a `run:` step (plain or list-item) whose command contains every needle.
fn has_run(block: &str, needles: &[&str]) -> bool {
    block.lines().any(|line| {
        let trimmed = line.trim_start();
        let trimmed = trimmed.strip_prefix("- ").unwrap_or(trimmed);
        let Some(command) = trimmed.strip_prefix("run:") else {
            return false;
        };
        needles.iter().all(|needle| command.contains(needle))
    })
}

#[test]
fn ci_builds_lints_and_tests_with_whisper_on_every_os() {
    // Catches: a missing job, a job that drops an OS from its matrix, a whisper step that never
    // enables the feature, and a clippy step without -D warnings. Linux and Windows run one job per
    // check; macOS runs all of them in its one `macos` job (#2169).
    let macos = job_block(CHECK_WORKFLOW, "macos");
    assert!(macos.contains("runs-on: macos-latest"), "job macos does not run on macos-latest");
    let checks: [(&str, &[&str]); 3] = [
        ("build", &["cargo build", "--features", "whisper"]),
        ("clippy", &["cargo clippy", "--features", "whisper", "-D warnings"]),
        ("test", &["cargo test", "--features", "whisper"]),
    ];
    for (job, needles) in checks {
        let block = job_block(CHECK_WORKFLOW, job);
        for os in ["ubuntu-latest", "windows-latest"] {
            assert!(block.contains(os), "job {job} does not run on {os}");
        }
        assert!(has_run(block, needles), "no whisper {job} step");
        assert!(has_run(macos, needles), "no whisper {job} step in the macos job");
    }
}

#[test]
fn the_worker_does_not_tell_the_user_to_set_the_developer_variable() {
    // Catches: the extraction landing but the old inline `Err("... set WAVCRAFT_FAKE_SPEECH=1")`
    // left in place. The env-var reader and the module/tests documentation may still name it.
    let offenders: Vec<&str> =
        TRANSCRIPT_RUN.iter().flat_map(|src| src.lines()).filter(|line| line.contains("WAVCRAFT_FAKE_SPEECH") && line.contains("Err(")).collect();
    assert!(offenders.is_empty(), "a user-facing error still names the developer variable: {offenders:?}");
}
