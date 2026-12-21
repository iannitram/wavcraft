//! Integration tests for opening and decoding movie files via the video decoder.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Status, decode, frame_index, open_movie};

/// Creates a fresh scratch directory for the named video test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-video-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A 2 s, 24 fps, 160x96 H.264 clip made by ffmpeg, or `None` (the test then skips).
fn ffmpeg_clip(dir: &Path) -> Option<PathBuf> {
    let out = dir.join("clip.mp4");
    let ok = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=2:size=160x96:rate=24",
            "-c:v",
            "libx264",
            "-profile:v",
            "baseline",
            "-pix_fmt",
            "yuv420p",
            "-g",
            "12",
        ])
        .arg(&out)
        .status()
        .is_ok_and(|s| s.success());
    ok.then_some(out)
}

#[test]
fn decodes_one_frame_of_an_ffmpeg_h264_clip() {
    let dir = scratch("h264");
    let Some(clip) = ffmpeg_clip(&dir) else {
        eprintln!("skipped: ffmpeg (with libx264) is not available");
        return;
    };
    let (mut movie, info) = open_movie(&clip).unwrap_or_else(|s| panic!("open: {}", s.text()));
    assert_eq!((info.width, info.height, info.frames), (160, 96, 48));
    assert!((info.fps - 24.0).abs() < 1e-6 && (info.duration - 2.0).abs() < 0.01);
    let shown = decode(&mut movie, &info, 1.0).unwrap();
    assert_eq!((shown.index, shown.width, shown.height), (24, 160, 96));
    assert_eq!(shown.rgba.len(), 160 * 96 * 4);
    assert!(shown.rgba.chunks(4).any(|p| p[0] != p[1] || p[1] != p[2]), "testsrc has colour");
    // The pure mapping agrees with the demuxer's own index for this clip.
    for t in [0.0, 0.3, 1.0, 1.95] {
        assert_eq!(movie.frame_index_at(t), frame_index(t, info.fps, info.frames), "at {t} s");
    }
    // A time past the end falls back to the last frame.
    assert_eq!(decode(&mut movie, &info, 5.0).unwrap().index, 47);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_is_not_a_movie_is_reported_not_decoded() {
    let dir = scratch("junk");
    let junk = dir.join("junk.mp4");
    std::fs::write(&junk, b"not a movie at all, just some bytes").unwrap();
    assert!(matches!(open_movie(&junk), Err(Status::Failed(_))));
    assert!(matches!(open_movie(&dir.join("missing.mov")), Err(Status::Failed(_))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_movie_without_a_video_track_says_so() {
    let dir = scratch("novideo");
    let wav = dir.join("a.m4a");
    // An ISO file with only an ftyp box: a movie, with nothing to show.
    let mut bytes = Vec::new();
    bytes.extend(24u32.to_be_bytes());
    bytes.extend(b"ftypisom");
    bytes.extend(0u32.to_be_bytes());
    bytes.extend(b"isomiso2");
    std::fs::write(&wav, bytes).unwrap();
    let s = open_movie(&wav).err().map(|s| s.text()).unwrap_or_default();
    assert!(!s.is_empty());
    assert!(s.contains("no video track") || s.contains("Could not open"), "{s}");
    let _ = std::fs::remove_dir_all(&dir);
}
