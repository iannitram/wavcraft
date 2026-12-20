//! CLI integration tests for `convert` and `inspect` subcommands.

use super::{run, scratch, write_silent_wav, write_wav};

#[test]
fn wav_to_flac_and_back_is_identical() {
    let dir = scratch("roundtrip");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    let flac = dir.join("middle.flac");
    let out = dir.join("back.wav");
    let samples = write_wav(&src);
    assert!(run(&["convert", src.to_str().unwrap(), flac.to_str().unwrap()], &sessions).status.success());
    assert!(run(&["convert", flac.to_str().unwrap(), out.to_str().unwrap()], &sessions).status.success());
    let doc = wavcraft_core::Document::open(&out).expect("open result");
    let mut read = vec![0.0; samples.len()];
    doc.state.read(0, 0, &mut read).expect("read samples");
    assert_eq!(read.iter().map(|v| (v * 32768.0).round() as i16).collect::<Vec<_>>(), samples);
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_bad_flag_exits_2_with_a_message() {
    let dir = scratch("flag");
    let out = run(&["convert", "a.wav", "b.flac", "--nope"], &dir);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--nope"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_unknown_extension_is_refused() {
    let dir = scratch("extension");
    let src = dir.join("source.wav");
    write_wav(&src);
    let out = run(&["convert", src.to_str().unwrap(), dir.join("out.xyz").to_str().unwrap()], &dir);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no save format"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn no_session_is_left_behind() {
    let dir = scratch("session");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    write_wav(&src);
    assert!(run(&["convert", src.to_str().unwrap(), dir.join("ok.flac").to_str().unwrap()], &sessions).status.success());
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let failed = run(&["convert", src.to_str().unwrap(), dir.join("bad.xyz").to_str().unwrap()], &sessions);
    assert_eq!(failed.status.code(), Some(2));
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_missing_input_exits_2_with_a_message_and_leaves_no_session() {
    let dir = scratch("missing-input");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let out = run(&["convert", dir.join("no-such.wav").to_str().unwrap(), dir.join("out.flac").to_str().unwrap()], &sessions);
    assert_eq!(out.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&out.stderr).trim().is_empty());
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn inspect_prints_the_properties_rows() {
    let dir = scratch("inspect");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("one-second.wav");
    write_silent_wav(&src, 48_000, 2, 48_000);
    let out = run(&["inspect", src.to_str().unwrap()], &sessions);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stderr.is_empty());
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = text.lines().collect();
    for wanted in ["Sample rate: 48000 Hz", "Channels: 2", "Bit depth: 16-bit integer", "Format: WAV", "Duration: 0:01.000 (48000 frames)"] {
        assert!(lines.contains(&wanted), "missing line {wanted:?} in {text:?}");
    }
    assert!(lines.iter().any(|l| l.starts_with("Path: ")), "no Path line in {text:?}");
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn inspect_of_a_missing_file_exits_2_with_its_name() {
    let dir = scratch("inspect-missing");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let out = run(&["inspect", dir.join("no-such.wav").to_str().unwrap()], &sessions);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no-such.wav"));
    assert!(out.stdout.is_empty());
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_unwritable_output_exits_2_with_a_message_and_leaves_no_session() {
    let dir = scratch("unwritable-output");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    write_wav(&src);
    // The folder above the output does not exist, so the save cannot create the file.
    let target = dir.join("no-such-folder").join("out.flac");
    let out = run(&["convert", src.to_str().unwrap(), target.to_str().unwrap()], &sessions);
    assert_eq!(out.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&out.stderr).trim().is_empty());
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}
