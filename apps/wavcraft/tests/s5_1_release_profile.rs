//! S5.1 (#1694): the release build is tuned and carries the commit it was built from.
//!
//! The About text and `wavcraft --version` are built inside the binary's private code, with no
//! public item an integration test can call, so the third test reads the two source files as text
//! instead.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(rel: &str) -> String {
    let path = manifest_dir().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The text of the root `[profile.release]` table: from its header line to the next line that
/// starts with `[`.
///
/// The `toml` crate is not a dependency of `wavcraft` or a workspace dev-dependency, so this does
/// plain text checks on the section rather than parsing the manifest.
fn release_profile(manifest: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for line in manifest.lines() {
        let trimmed = line.trim_start();
        if trimmed == "[profile.release]" {
            inside = true;
            continue;
        }
        if inside {
            if trimmed.starts_with('[') {
                break;
            }
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

#[test]
fn the_release_profile_is_tuned() {
    let manifest = read("../../Cargo.toml");
    let section = release_profile(&manifest);
    assert!(!section.trim().is_empty(), "the root Cargo.toml has no [profile.release] section");
    assert!(section.contains("lto = \"thin\""), "the release profile lacks `lto = \"thin\"`:\n{section}");
    assert!(section.contains("codegen-units = 1"), "the release profile lacks `codegen-units = 1`:\n{section}");
    assert!(
        section.lines().any(|l| l.trim_start().starts_with("split-debuginfo")),
        "the release profile lacks a split-debuginfo setting:\n{section}"
    );
}

#[test]
fn the_build_embeds_a_seven_character_commit_hash() {
    let commit = option_env!("WAVCRAFT_COMMIT");
    assert!(commit.is_some(), "WAVCRAFT_COMMIT is not embedded; build.rs should set it with cargo:rustc-env=WAVCRAFT_COMMIT=...");
    let commit = commit.unwrap_or_default();
    assert_eq!(commit.len(), 7, "WAVCRAFT_COMMIT should be a 7-character hash, got {commit:?}");
    assert!(commit.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')), "WAVCRAFT_COMMIT should be 7 lowercase hex digits, got {commit:?}");
}

#[test]
fn the_about_text_names_the_commit() {
    // Both texts live in private code, so check the source files that build them:
    // `apps/wavcraft/src/app.rs` builds the About text (the Help › About label and the `ABOUT`
    // control-channel answer) and `apps/wavcraft/src/main.rs` handles `--version`.
    let app = read("src/app.rs");
    let main = read("src/main.rs");
    assert!(app.contains("WAVCRAFT_COMMIT"), "apps/wavcraft/src/app.rs (the About text) does not name the embedded commit");
    assert!(main.contains("WAVCRAFT_COMMIT"), "apps/wavcraft/src/main.rs (the --version output) does not name the embedded commit");
}
