//! Bundle build, checksum, and smoke-run tests for `release.yml`.

use super::ci_checks::{run_lines, words};
use super::release_filters::{OSES, lines_on, uploads_on};
use super::yaml_helpers::{jobs, joined_strings, steps, text, workflow};

#[test]
fn release_yml_builds_the_three_bundles() {
    let wf = workflow("release.yml");
    let release_build = |l: &String| l.contains("cargo build") && words(l).iter().any(|w| w == "--release");
    let linux = lines_on(&wf, 0);
    assert!(linux.iter().any(release_build), "no live Linux step runs `cargo build --release`: {linux:#?}");
    assert!(!uploads_on(&wf, 0).trim().is_empty(), "no live Linux step uploads the Linux bundle with actions/upload-artifact");

    let mac = lines_on(&wf, 1);
    assert!(mac.iter().any(|l| l.contains("tools/macos/bundle.sh")), "no live macOS step runs tools/macos/bundle.sh: {mac:#?}");
    let mac_up = uploads_on(&wf, 1);
    assert!(mac_up.contains("WavCraft"), "no live macOS upload names the WavCraft.app bundle (or its archive): {mac_up:?}");

    let win = lines_on(&wf, 2);
    assert!(win.iter().any(release_build), "no live Windows step runs `cargo build --release`: {win:#?}");
    let win_up = uploads_on(&wf, 2);
    for name in ["wavcraft.exe", "wavcraft.com"] {
        assert!(win_up.contains(name), "no live Windows upload names {name}: {win_up:?}");
    }
    assert!(
        win.iter().any(|l| l.contains("wavcraft_com.exe") && l.contains("wavcraft.com")),
        "no live Windows step turns the built wavcraft_com.exe into wavcraft.com: {win:#?}"
    );
}

#[test]
fn release_yml_writes_and_uploads_a_sha256sums_file() {
    let wf = workflow("release.yml");
    let mut writes = false;
    let mut uploads = false;
    for (_, job) in jobs(&wf) {
        for step in steps(job) {
            if run_lines(step).iter().any(|l| (l.contains("sha256sum") || l.contains("shasum -a 256")) && l.contains("SHA256SUMS")) {
                writes = true;
            }
            if text(&step["uses"]).starts_with("actions/upload-artifact") && joined_strings(&step["with"]["path"]).contains("SHA256SUMS") {
                uploads = true;
            }
        }
    }
    assert!(writes, "no live step writes SHA256SUMS with sha256sum or shasum -a 256");
    assert!(uploads, "no live actions/upload-artifact step uploads SHA256SUMS");
}

#[test]
fn release_yml_smoke_runs_inspect_and_mcp_on_every_system() {
    let wf = workflow("release.yml");
    for (os, (name, _, _)) in OSES.iter().enumerate() {
        let lines = lines_on(&wf, os);
        // On Windows the smoke runs go through the console companion, the way a terminal user runs them;
        // the program name is matched without case (the macOS bundle's binary is `WavCraft`).
        let program = if os == 2 { "wavcraft.com" } else { "wavcraft" };
        for sub in ["inspect", "mcp"] {
            let hit = lines.iter().any(|l| l.to_lowercase().contains(program) && words(l).iter().any(|w| w == sub));
            assert!(hit, "no live {name} step runs `{program} {sub}` on the built bundle: {lines:#?}");
        }
    }
}
