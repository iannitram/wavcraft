use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::channel;

use super::decode::{decode, open_movie};
use super::panel::VideoPanel;
use super::types::{PictureScale, Status, frame_index, picture_size};

#[test]
fn disconnect_answers_outstanding_requests_with_err() {
    let (request_tx, _request_rx) = channel();
    let (message_tx, message_rx) = channel();
    let mut panel = VideoPanel {
        path: PathBuf::new(),
        status: Status::Loading,
        tx: request_tx,
        rx: message_rx,
        seq: 0,
        outstanding: Vec::new(),
        auto_seq: 0,
        in_flight: false,
        last_asked: None,
        shown_seq: 0,
        texture: None,
        shown: None,
        last_error: None,
        scale: Cell::new(PictureScale::default()),
        full_screen: Cell::new(false),
    };
    panel.request(0.0, true);
    drop(message_tx);

    assert!(panel.poll(&egui::Context::default()).contains(&(1, "ERR video detached".to_string())));
}

#[test]
fn frame_index_maps_time_through_the_frame_rate() {
    assert_eq!(frame_index(0.0, 24.0, 48), Some(0));
    assert_eq!(frame_index(0.5, 24.0, 48), Some(12));
    assert_eq!(frame_index(0.0416, 24.0, 48), Some(0), "just before frame 1 is still frame 0");
    assert_eq!(frame_index(1.0 / 24.0, 24.0, 48), Some(1));
    assert_eq!(frame_index(1.999, 24.0, 48), Some(47));
    assert_eq!(frame_index(2.0, 24.0, 48), Some(47), "the end shows the last frame");
    assert_eq!(frame_index(99.0, 24.0, 48), Some(47));
    assert_eq!(frame_index(0.5, 29.97, 60), Some(14));
    // A time worked out from a sample position (k / rate) must not fall under its frame.
    assert_eq!(frame_index(12.0 / 24.0, 24.0, 48), Some(12));
    assert_eq!(frame_index(36_000.0 / 48_000.0, 24.0, 48), Some(18));
}

#[test]
fn frame_index_refuses_what_has_no_picture() {
    assert_eq!(frame_index(-0.1, 24.0, 48), None);
    assert_eq!(frame_index(f64::NAN, 24.0, 48), None);
    assert_eq!(frame_index(f64::INFINITY, 24.0, 48), None);
    assert_eq!(frame_index(0.0, 24.0, 0), None);
    assert_eq!(frame_index(0.0, 0.0, 10), None);
    assert_eq!(frame_index(0.0, f64::NAN, 10), None);
}

#[test]
fn fit_scales_up_and_down_keeping_the_aspect() {
    let [w, h] = picture_size([1920.0, 1080.0], [960.0, 500.0], PictureScale::Fit);
    assert!((w - 888.888_9).abs() < 1e-2 && (h - 500.0).abs() < 1e-2);
    let [w, h] = picture_size([320.0, 240.0], [960.0, 500.0], PictureScale::Fit);
    assert!((w - 666.666_7).abs() < 1e-2 && (h - 500.0).abs() < 1e-2);
}

#[test]
fn best_fit_never_enlarges_the_picture() {
    assert_eq!(picture_size([320.0, 240.0], [960.0, 500.0], PictureScale::BestFit), [320.0, 240.0]);
    let [w, h] = picture_size([1920.0, 1080.0], [960.0, 500.0], PictureScale::BestFit);
    assert!((w - 888.888_9).abs() < 1e-2 && (h - 500.0).abs() < 1e-2);
}

#[test]
fn actual_is_the_native_size() {
    assert_eq!(picture_size([320.0, 240.0], [960.0, 500.0], PictureScale::Actual), [320.0, 240.0]);
    assert_eq!(picture_size([1920.0, 1080.0], [960.0, 500.0], PictureScale::Actual), [1920.0, 1080.0]);
}

#[test]
fn a_picture_without_a_size_has_no_size() {
    for scale in [PictureScale::Fit, PictureScale::BestFit, PictureScale::Actual] {
        assert_eq!(picture_size([0.0, 100.0], [960.0, 500.0], scale), [0.0, 0.0]);
        assert_eq!(picture_size([f32::NAN, 100.0], [960.0, 500.0], scale), [0.0, 0.0]);
    }
}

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
