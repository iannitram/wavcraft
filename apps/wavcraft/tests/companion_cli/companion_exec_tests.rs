//! Windows companion tests for `convert`, `run`, and missing-sibling failure handling.

use super::companion_helpers::{companion_exe, run, run_exe, scratch, write_silent_wav, write_stereo_tone, write_wav};

#[test]
fn the_companion_forwards_convert() {
    let dir = scratch("companion-convert");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).expect("sessions folder");
    let src = dir.join("source.wav");
    let samples = write_wav(&src);
    let flac = dir.join("out.flac");
    let out = run(&["convert", src.to_str().expect("utf-8 path"), flac.to_str().expect("utf-8 path")], &sessions);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert!(flac.is_file(), "the companion's convert wrote no output file");
    let doc = wavcraft_core::Document::open(&flac).expect("open the converted file");
    let mut read = vec![0.0; samples.len()];
    doc.state.read(0, 0, &mut read).expect("read samples");
    assert_eq!(read.iter().map(|v| (v * 32768.0).round() as i16).collect::<Vec<_>>(), samples);
    assert!(std::fs::read_dir(&sessions).expect("read sessions").next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_companion_forwards_run() {
    let dir = scratch("companion-run");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).expect("sessions folder");
    let src = dir.join("tone.wav");
    write_stereo_tone(&src);
    let script = dir.join("script.txt");
    std::fs::write(&script, "SELECT 1000 2000\nACTION edit.delete\n").expect("write the script");
    let out_path = dir.join("out.wav");
    let out = run(
        &["run", script.to_str().expect("utf-8 path"), src.to_str().expect("utf-8 path"), "-o", out_path.to_str().expect("utf-8 path")],
        &sessions,
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let doc = wavcraft_core::Document::open(&out_path).expect("open the run output");
    assert_eq!(doc.state.len_frames(), 19000);
    drop(doc);
    assert!(std::fs::read_dir(&sessions).expect("read sessions").next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_companion_runs_the_wavcraft_exe_beside_it_and_fails_cleanly_without_one() {
    // A copy of the companion alone in a folder has no wavcraft.exe to forward to: it does the
    // work by forwarding, not by doing it itself, so it must fail with a message naming the
    // missing program.
    let dir = scratch("companion-alone");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).expect("sessions folder");
    let alone = dir.join("wavcraft.com");
    std::fs::copy(companion_exe(), &alone).expect("copy the companion");
    let src = dir.join("one-second.wav");
    write_silent_wav(&src, 48_000, 2, 48_000);
    let out = run_exe(&alone, &["inspect", src.to_str().expect("utf-8 path")], &sessions);
    assert_ne!(out.status.code(), Some(0), "the lone companion succeeded with no wavcraft.exe beside it");
    assert!(out.stdout.is_empty(), "stdout: {}", String::from_utf8_lossy(&out.stdout));
    assert!(String::from_utf8_lossy(&out.stderr).contains("wavcraft.exe"), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let _ = std::fs::remove_dir_all(dir);
}
