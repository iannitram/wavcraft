//! CLI integration tests for window-only flag guards, `--help`, and `--bits`.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::process::Command;

use super::{run, scratch, write_wav};

#[test]
fn window_only_flags_with_subcommands_exit_2_and_keep_preferences() {
    let dir = scratch("window-flags-refused");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    write_wav(&src);
    let flac = dir.join("out.flac");

    // Place a sentinel settings.txt in a temporary config directory so we prove
    // `--reset-preferences` with a subcommand never touches preferences.
    let cfg_root = dir.join("cfg");
    let settings_file = if cfg!(target_os = "macos") {
        cfg_root.join("Library").join("Application Support").join("wavcraft").join("settings.txt")
    } else {
        cfg_root.join("wavcraft").join("settings.txt")
    };
    std::fs::create_dir_all(settings_file.parent().unwrap()).unwrap();
    let sentinel = "session_folder = /sentinel/keep\n";
    std::fs::write(&settings_file, sentinel).unwrap();

    let run_with_cfg = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_wavcraft"))
            .args(args)
            .arg("--session-dir")
            .arg(&sessions)
            .env("XDG_CONFIG_HOME", &cfg_root)
            .env("HOME", &cfg_root)
            .env("APPDATA", &cfg_root)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .output()
            .expect("run wavcraft")
    };

    let cases: Vec<(&str, Vec<&str>)> = vec![
        ("--reset-preferences", vec!["--reset-preferences", "convert", src.to_str().unwrap(), flac.to_str().unwrap()]),
        ("--record-now", vec!["--record-now", "inspect", src.to_str().unwrap()]),
        ("--test-hang", vec!["inspect", src.to_str().unwrap(), "--test-hang"]),
        ("--window-size", vec!["--window-size", "800x600", "convert", src.to_str().unwrap(), flac.to_str().unwrap()]),
    ];
    for (flag, args) in cases {
        let out = run_with_cfg(&args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: stdout={}", String::from_utf8_lossy(&out.stdout));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(flag), "{args:?}: stderr={stderr:?}");
    }
    assert!(!flac.exists(), "convert should not run when a window-only flag is given");
    assert_eq!(std::fs::read_to_string(&settings_file).unwrap(), sentinel);
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_subcommand_help_flag_prints_its_usage_and_exits_0() {
    let dir = scratch("help");
    for sub in ["run", "convert", "inspect", "mcp"] {
        let out = run(&[sub, "--help"], &dir);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(0), "{sub} --help: {}", String::from_utf8_lossy(&out.stderr));
        assert!(stdout.starts_with(&format!("usage: wavcraft {sub}")), "{sub} --help printed {stdout:?}");
        assert!(out.stderr.is_empty(), "{sub} --help wrote to stderr");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// The bits per sample a WAV file's fmt chunk declares (offset 34 in a plain header).
fn wav_bits(path: &Path) -> u16 {
    let bytes = std::fs::read(path).expect("converted WAV");
    assert_eq!(&bytes[..4], b"RIFF");
    u16::from_le_bytes([bytes[34], bytes[35]])
}

#[test]
fn convert_bits_writes_the_wav_at_that_depth_and_keeps_every_sample() {
    let dir = scratch("bits");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    let out = dir.join("deep.wav");
    let samples = write_wav(&src);
    let result = run(&["convert", src.to_str().unwrap(), out.to_str().unwrap(), "--bits", "24"], &sessions);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    assert_eq!(wav_bits(&out), 24);
    let doc = wavcraft_core::Document::open(&out).expect("open result");
    let mut read = vec![0.0; samples.len()];
    doc.state.read(0, 0, &mut read).expect("read samples");
    assert_eq!(read.iter().map(|v| (v * 32768.0).round() as i16).collect::<Vec<_>>(), samples);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn convert_without_bits_keeps_the_sample_type() {
    let dir = scratch("no-bits");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    let out = dir.join("same.wav");
    write_wav(&src);
    assert!(run(&["convert", src.to_str().unwrap(), out.to_str().unwrap()], &sessions).status.success());
    assert_eq!(wav_bits(&out), 16);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn convert_bits_refuses_a_bad_value_and_writes_nothing() {
    let dir = scratch("bad-bits");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    let out = dir.join("never.wav");
    write_wav(&src);
    for args in [["--bits", "20"], ["--bits", "banana"]] {
        let result = run(&["convert", src.to_str().unwrap(), out.to_str().unwrap(), args[0], args[1]], &sessions);
        assert_eq!(result.status.code(), Some(2), "--bits {}", args[1]);
        assert!(String::from_utf8_lossy(&result.stderr).contains("--bits must be 16, 24 or 32"), "the message names the flag and the choices");
        assert!(!out.exists(), "--bits {} wrote a file", args[1]);
    }
    let missing = run(&["convert", src.to_str().unwrap(), out.to_str().unwrap(), "--bits"], &sessions);
    assert_eq!(missing.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("--bits needs a number"));
    assert!(!out.exists());
    let _ = std::fs::remove_dir_all(dir);
}
