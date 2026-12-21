//! Graphics logging and `src/main.rs` source-wiring tests for S5.4.

use super::super::*;
use super::{adapter, adapter_error};
use eframe::wgpu::{Backend, DeviceType};

#[test]
fn the_selected_adapter_and_backend_are_logged() {
    let _log = craft_log::testing::capture();
    let info = adapter("Fallback Test GPU 4321", Backend::Vulkan, DeviceType::IntegratedGpu);
    log_selected_adapter(&info);
    let lines = craft_log::testing::captured();
    let line = lines
        .iter()
        .find(|l| l.contains("Fallback Test GPU 4321"))
        .unwrap_or_else(|| panic!("no log line names the selected adapter; captured: {lines:?}"));
    assert!(line.to_ascii_lowercase().contains("vulkan"), "the adapter log line must name the backend: {line}");
    let mut words = line.split_whitespace();
    let level = words.nth(1).unwrap_or("");
    assert!(level == "INFO" || level == "WARN", "the line must be logged at info or warn so the default filter keeps it: {line}");
    let target = line.split("] ").nth(1).and_then(|rest| rest.split(": ").next()).unwrap_or("");
    assert!(target == "wavcraft" || target.starts_with("wavcraft::"), "the line must be under the wavcraft target, got {target:?}: {line}");
}

#[test]
fn the_failed_first_attempt_and_the_fallback_are_logged() {
    let _log = craft_log::testing::capture();
    log_gl_fallback(&adapter_error("Fallback probe 9876"));
    let lines = craft_log::testing::captured();
    let in_wavcraft = |line: &&String| {
        let target = line.split("] ").nth(1).and_then(|rest| rest.split(": ").next()).unwrap_or("");
        target == "wavcraft" || target.starts_with("wavcraft::")
    };
    let first = lines
        .iter()
        .filter(in_wavcraft)
        .find(|l| l.contains("Fallback probe 9876"))
        .unwrap_or_else(|| panic!("no wavcraft log line names the first attempt's error; captured: {lines:?}"));
    assert_eq!(first.split_whitespace().nth(1), Some("WARN"), "the failed first attempt must be logged at warn: {first}");
    let names_gl = |line: &&String| {
        let message = line.split("] ").nth(1).unwrap_or("").to_ascii_lowercase();
        message.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| word == "gl" || word == "opengl")
    };
    assert!(lines.iter().filter(in_wavcraft).any(|l| names_gl(&l)), "a wavcraft log line must say the retry uses GL/OpenGL; captured: {lines:?}");
}

/// `src/main.rs` with comments and string literal contents removed, cut at its first
/// `#[cfg(test)]` (the test modules stay at the end of the file), so neither a comment, a string
/// nor test code can satisfy the source check.
fn main_rs_code() -> String {
    let src = include_str!("../main.rs");
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < chars.len() {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            out.push(' ');
        } else if c == '\'' && next == Some('"') && chars.get(i + 2) == Some(&'\'') {
            out.push_str("' '");
            i += 3;
        } else if c == '"' {
            out.push('"');
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                i += if chars[i] == '\\' { 2 } else { 1 };
            }
            out.push('"');
            i += 1;
        } else {
            out.push(c);
            i += 1;
        }
    }
    match out.find("#[cfg(test)]") {
        Some(at) => out[..at].to_owned(),
        None => out,
    }
}

/// Calls of `name(` in `code` that are not its own `fn name(` definition.
fn calls(code: &str, name: &str) -> usize {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let needle = format!("{name}(");
    code.match_indices(&needle)
        .filter(|(at, _)| {
            let before = &code[..*at];
            if before.ends_with(ident) {
                return false;
            }
            let before = before.trim_end();
            let is_definition = before.strip_suffix("fn").is_some_and(|rest| !rest.ends_with(ident));
            !is_definition
        })
        .count()
}

#[test]
fn the_selector_and_the_gl_retry_are_wired_in_main() {
    let code = main_rs_code();
    assert!(code.contains("native_adapter_selector"), "src/main.rs code never sets native_adapter_selector");
    assert!(calls(&code, "pick_adapter") >= 1, "the adapter selector in src/main.rs must choose with pick_adapter");
    assert!(calls(&code, "log_selected_adapter") >= 1, "the adapter selector in src/main.rs must log the pick with log_selected_adapter");
    assert!(calls(&code, "should_retry_with_gl") >= 1, "main must decide the GL retry with should_retry_with_gl");
    assert!(calls(&code, "log_gl_fallback") >= 1, "main must log the failed first attempt with log_gl_fallback");
    assert!(calls(&code, "configure_gl_fallback") >= 1, "main must configure the retry with configure_gl_fallback");
    assert!(calls(&code, "run_native") >= 2, "main must call eframe::run_native for the first attempt and again for the GL retry");
}
