//! Headless `SAVE` metadata, container fallback, and MP3 option tests.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

use wavcraft_automation::Backend;
use wavcraft_automation::headless::Headless;

use crate::{FRAMES, current, scratch, source_samples, write_wav};

/// `write_wav`'s file with one more chunk (`note`, 12 bytes) after `data`, the kind a save
/// copies when "Include markers and other metadata" is on.
fn write_wav_with_a_chunk(path: &Path, channels: &[Vec<i32>]) {
    write_wav(path, channels);
    let mut bytes = std::fs::read(path).expect("read the test WAV back");
    bytes.extend_from_slice(b"note");
    bytes.extend_from_slice(&12u32.to_le_bytes());
    bytes.extend_from_slice(b"twelve bytes");
    let riff = (bytes.len() - 8) as u32;
    bytes[4..8].copy_from_slice(&riff.to_le_bytes());
    std::fs::write(path, bytes).expect("write the test WAV");
}

#[test]
fn save_meta_0_writes_only_audio() {
    let dir = scratch("save-meta");
    let src = dir.join("src.wav");
    let (with, without) = (dir.join("with.wav"), dir.join("without.wav"));
    write_wav_with_a_chunk(&src, &source_samples());
    let mut b = Headless::new(&dir);
    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    let data = (FRAMES * 2 * 2) as u64;

    assert_eq!(b.answer_line(&format!("SAVE {}", with.display())), "OK");
    assert!(std::fs::metadata(&with).expect("saved").len() > 44 + data, "metadata is on by default: the chunk is kept");
    assert_eq!(b.answer_line(&format!("SAVE {} meta=0", without.display())), "OK");
    assert_eq!(std::fs::metadata(&without).expect("saved").len(), 44 + data, "only the header and the samples");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_picks_the_window_s_format_for_a_name_without_one_or_a_container() {
    let dir = scratch("save-containers");
    let src = dir.join("src.wav");
    write_wav(&src, &source_samples());
    let mut b = Headless::new(&dir);
    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    assert_eq!(b.answer_line(&format!("SAVE {}", dir.join("plain").display())), "OK");
    assert!(dir.join("plain.wav").exists(), "a name without an extension is saved as a WAV");
    assert_eq!(b.answer_line(&format!("SAVE {}", dir.join("o.w64").display())), "OK");
    let mut reread = Headless::new(&dir);
    assert_eq!(reread.answer_line(&format!("OPEN {}", dir.join("o.w64").display())), "OK");
    assert_eq!(current(&reread), source_samples(), "the Wave64 file holds the samples");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_mp3_with_options() {
    let dir = scratch("save-mp3");
    let src = dir.join("src.wav");
    let frames: usize = 240_000;
    let left = (0..frames).map(|i| ((i as f64 * 0.05).sin() * 8000.0) as i32).collect();
    let right = (0..frames).map(|i| ((i as f64 * 0.07).sin() * 8000.0) as i32).collect();
    write_wav(&src, &[left, right]);
    let mut b = Headless::new(&dir);
    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    let size = |p: &Path| std::fs::metadata(p).expect("an MP3 file").len();
    // No options first: SAVE's bit rate and channels stay for later saves, as the window keeps them.
    let default = dir.join("default.mp3");
    assert_eq!(b.answer_line(&format!("SAVE {}", default.display())), "OK");
    let n = size(&default);
    assert!((119_000..=122_500).contains(&n), "192 kbps stereo is 119000 to 122500 bytes, got {n}");
    let mono = dir.join("mono128.mp3");
    assert_eq!(b.answer_line(&format!("SAVE {} bitrate=128 channels=1", mono.display())), "OK");
    let n = size(&mono);
    assert!((78_400..=81_600).contains(&n), "128 kbps mono is 78400 to 81600 bytes, got {n}");
    let bad = dir.join("bad.mp3");
    let answer = b.answer_line(&format!("SAVE {} bitrate=100", bad.display()));
    assert!(answer.starts_with("ERR") && answer.contains("bitrate="), "bitrate=100 is refused, got {answer:?}");
    assert!(!bad.exists(), "a refused save makes no file");
    let _ = std::fs::remove_dir_all(&dir);
}
