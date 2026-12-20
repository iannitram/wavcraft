//! Source-level checks for `wavcraft_com.rs` and corresponding `docs/code-map.md` entries.

use super::yaml_helpers::read;

/// The companion's source with `//` comments removed.
fn companion_code() -> String {
    read("src/bin/wavcraft_com.rs").lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_companion_is_safe_std_only_and_inherits_its_handles() {
    let code = companion_code();
    for banned in
        ["unsafe", "AttachConsole", "AllocConsole", "windows_subsystem", "windows_sys", "winapi", "extern crate", "Stdio::piped", "Stdio::null"]
    {
        assert!(!code.contains(banned), "the companion's code contains `{banned}`; it is a std-only console program that inherits its handles");
    }
    for line in code.lines().map(str::trim).filter(|l| l.starts_with("use ")) {
        assert!(line.starts_with("use std::"), "the companion uses only std, but has `{line}`");
    }
    assert!(code.contains("current_exe"), "the companion finds wavcraft.exe beside itself (std::env::current_exe)");
}

// ---- The code map ----

/// One section of `docs/code-map.md`: from its heading line to the next heading line.
fn code_map_section(heading: &str) -> String {
    let map = read("../../docs/code-map.md");
    let mut out = String::new();
    let mut inside = false;
    for line in map.lines() {
        if line.starts_with("## ") || line.starts_with("### ") {
            inside = line.starts_with(heading);
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

#[test]
fn the_code_map_moves_s5_2_from_planned_to_present() {
    let map = read("../../docs/code-map.md");
    for path in ["apps/wavcraft/src/bin/wavcraft_com.rs", ".github/workflows/release.yml"] {
        let row = format!("| `{path}` |");
        assert!(map.lines().any(|l| l.starts_with(&row)), "the code map has no file row for {path}");
    }
    assert!(map.lines().any(|l| l.starts_with("| `WAVCRAFT_COMPANION_EXE`")), "the code map's test-variable table has no WAVCRAFT_COMPANION_EXE row");
    let planned = code_map_section("## Planned, not on main");
    assert!(!planned.trim().is_empty(), "the code map has no `## Planned, not on main` section");
    assert!(!planned.contains("no console companion binary yet"), "the Planned N2.5/S5.2 row still says there is no console companion:\n{planned}");
    let gaps = code_map_section("### What CI does not cover");
    assert!(!gaps.trim().is_empty(), "the code map has no `### What CI does not cover` section");
    assert!(!gaps.contains("S5.2 adds them"), "the release-build bullet still says S5.2 adds them:\n{gaps}");
    assert!(!gaps.contains("- No release build"), "the release-build bullet still says CI makes no release build:\n{gaps}");
}
