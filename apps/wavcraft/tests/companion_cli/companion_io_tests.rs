//! Windows companion tests for PE subsystem, `inspect`, MCP stdio, and exit codes.

use std::io::Write;
use std::process::{Command, Stdio};

use super::companion_helpers::{companion_exe, run, scratch, write_silent_wav, write_wav};

#[test]
fn the_companion_is_a_console_subsystem_program() {
    // The PE optional header's Subsystem field: 3 is IMAGE_SUBSYSTEM_WINDOWS_CUI (console),
    // 2 is the windowed GUI subsystem that hides output from a terminal.
    let bytes = std::fs::read(companion_exe()).expect("read the companion binary");
    assert_eq!(&bytes[..2], b"MZ", "the companion is not a Windows executable");
    let pe = u32::from_le_bytes(bytes[0x3c..0x40].try_into().expect("e_lfanew")) as usize;
    assert_eq!(&bytes[pe..pe + 4], b"PE\0\0", "the companion has no PE header");
    let optional = pe + 4 + 20;
    let subsystem = u16::from_le_bytes(bytes[optional + 68..optional + 70].try_into().expect("subsystem"));
    assert_eq!(subsystem, 3, "the companion must be a console-subsystem program");
}

#[test]
fn the_companion_forwards_inspect_and_prints_the_properties_rows() {
    let dir = scratch("companion-inspect");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).expect("sessions folder");
    let src = dir.join("one-second.wav");
    write_silent_wav(&src, 48_000, 2, 48_000);
    let out = run(&["inspect", src.to_str().expect("utf-8 path")], &sessions);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert!(out.stderr.is_empty(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = text.lines().collect();
    for wanted in ["Sample rate: 48000 Hz", "Channels: 2", "Bit depth: 16-bit integer", "Format: WAV", "Duration: 0:01.000 (48000 frames)"] {
        assert!(lines.contains(&wanted), "missing line {wanted:?} in {text:?}");
    }
    assert!(lines.iter().any(|l| l.starts_with("Path: ")), "no Path line in {text:?}");
    assert!(std::fs::read_dir(&sessions).expect("read sessions").next().is_none(), "a session was left behind");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_companion_forwards_a_tools_call_over_mcp_stdio() {
    let dir = scratch("companion-mcp");
    let wav = dir.join("source.wav");
    write_wav(&wav);
    let open = serde_json::json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "open", "arguments": {"path": wav.to_str().expect("utf-8 path")}}
    });
    let select = serde_json::json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": {"name": "select", "arguments": {"start": 10, "end": 20}}
    });
    let input = format!("{open}\n{select}\n");
    let mut child = Command::new(companion_exe())
        .args(["mcp"])
        .env("WAVCRAFT_SESSION_DIR", &dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAVCRAFT_CONTROL_PORT")
        .env_remove("WAVCRAFT_CONTROL_TOKEN_FILE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run the companion");
    let mut stdin = child.stdin.take().expect("child stdin");
    stdin.write_all(input.as_bytes()).expect("write stdin");
    drop(stdin);
    let out = child.wait_with_output().expect("wait for the companion");
    assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).expect("utf-8 stdout");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "stdout was: {text}");
    let first: serde_json::Value = serde_json::from_str(lines[0]).expect("first reply is JSON");
    assert_eq!(first["id"], 1);
    let reply: serde_json::Value = serde_json::from_str(lines[1]).expect("second reply is JSON");
    assert_eq!(reply["id"], 2);
    assert_eq!(reply["result"]["isError"], false);
    assert_eq!(reply["result"]["content"][0]["text"], "selection=10-20");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_companion_forwards_the_child_exit_code() {
    let dir = scratch("companion-exit-code");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).expect("sessions folder");
    let out = run(&["inspect", dir.join("no-such.wav").to_str().expect("utf-8 path")], &sessions);
    assert_eq!(out.status.code(), Some(2), "stdout: {}", String::from_utf8_lossy(&out.stdout));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no-such.wav"), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert!(out.stdout.is_empty());
    let bad = run(&["convert", "a.wav", "b.flac", "--nope"], &sessions);
    assert_eq!(bad.status.code(), Some(2), "a refused flag should exit 2 through the companion");
    assert!(String::from_utf8_lossy(&bad.stderr).contains("--nope"), "stderr: {}", String::from_utf8_lossy(&bad.stderr));
    let _ = std::fs::remove_dir_all(dir);
}
