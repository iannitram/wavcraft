//! Tests for `MultitrackPrefs::load`, `MultitrackPrefs::save`, and `Settings::save` preservation.

use wavcraft_core::settings::Settings;
use wavcraft_core::settings::multitrack::{COMMENT, ClipColorMode, MultitrackPrefs};
use wavcraft_core::settings::video::VideoPrefs;

use super::{CUSTOM_BLOCK, TempDir, custom};

#[test]
fn load_of_a_missing_or_garbage_file_gives_the_defaults() {
    let dir = TempDir::new("load");
    assert_eq!(MultitrackPrefs::load(&dir.0.join("nope.txt")), MultitrackPrefs::default());
    assert_eq!(MultitrackPrefs::load(&dir.0.join("no-folder").join("settings.txt")), MultitrackPrefs::default());
    let garbage = dir.0.join("garbage.txt");
    std::fs::write(&garbage, [0xff, 0xfe, 0x00, 0x9f]).unwrap();
    assert_eq!(MultitrackPrefs::load(&garbage), MultitrackPrefs::default());
    assert_eq!(MultitrackPrefs::load(&dir.0), MultitrackPrefs::default());
    let good = dir.0.join("good.txt");
    std::fs::write(&good, format!("session_folder = /home/user/s\n{CUSTOM_BLOCK}")).unwrap();
    assert_eq!(MultitrackPrefs::load(&good), custom());
}

#[test]
fn load_of_a_half_corrupt_file_keeps_what_is_good() {
    let dir = TempDir::new("half");
    let file = dir.0.join("settings.txt");
    std::fs::write(&file, "multitrack_track_height = 250\nmultitrack_clip_crossfade_ms = banana\nmultitrack_clip_color = clip\n").unwrap();
    let p = MultitrackPrefs::load(&file);
    assert_eq!((p.track_height(), p.clip_crossfade_ms(), p.clip_color()), (250, 5, ClipColorMode::Clip));
}

#[test]
fn save_makes_the_folder_and_load_reads_it_back() {
    let dir = TempDir::new("save");
    let file = dir.0.join("deeper").join("wavcraft").join("settings.txt");
    custom().save(&file).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), format!("{COMMENT}\n{CUSTOM_BLOCK}"));
    assert_eq!(MultitrackPrefs::load(&file), custom());
    assert!(!file.with_extension("txt.new").exists());
}

#[test]
fn save_keeps_the_settings_lines_and_replaces_its_own() {
    let dir = TempDir::new("keep");
    let file = dir.0.join("settings.txt");
    let mut settings = Settings::default();
    settings.set("session_folder", "/home/user/s").unwrap();
    settings.set("crossfade_edge_ms", "11").unwrap();
    settings.save(&file).unwrap();
    let before = Settings::load(&file);
    custom().save(&file).unwrap();
    assert_eq!(Settings::load(&file), before);
    assert_eq!(MultitrackPrefs::load(&file), custom());
    MultitrackPrefs::default().save(&file).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.matches("multitrack_track_height").count(), 1);
    assert_eq!(text.matches(COMMENT).count(), 1);
    assert!(text.contains("session_folder = /home/user/s\n"));
    assert_eq!(MultitrackPrefs::load(&file), MultitrackPrefs::default());
    assert_eq!(Settings::load(&file), before);
}

#[test]
fn settings_save_keeps_multitrack_and_video_preferences() {
    let dir = TempDir::new("settings-keep-lines");
    let file = dir.0.join("settings.txt");
    custom().save(&file).unwrap();
    let mut video = VideoPrefs::default();
    video.set("video_overlay_size", "12").unwrap();
    std::fs::write(&file, video.serialize(&std::fs::read_to_string(&file).unwrap())).unwrap();

    Settings::default().save(&file).unwrap();

    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("multitrack_track_height = 200\n"));
    assert!(text.contains("multitrack_clip_crossfade_ms = 40\n"));
    assert!(text.contains("multitrack_clip_color = clip\n"));
    assert!(text.contains("video_overlay_size = 12\n"));
}

#[test]
fn save_over_an_unreadable_file_just_writes_ours() {
    let dir = TempDir::new("over");
    let file = dir.0.join("settings.txt");
    std::fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
    custom().save(&file).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), format!("{COMMENT}\n{CUSTOM_BLOCK}"));
}

#[test]
fn settings_save_twice_keeps_each_comment_once_and_the_file_unchanged() {
    let dir = TempDir::new("settings-save-twice");
    let file = dir.0.join("settings.txt");
    custom().save(&file).unwrap();
    let mut video = VideoPrefs::default();
    video.set("video_overlay_size", "12").unwrap();
    std::fs::write(&file, video.serialize(&std::fs::read_to_string(&file).unwrap())).unwrap();
    let mut settings = Settings::default();
    settings.set("session_folder", "/home/user/s").unwrap();

    settings.save(&file).unwrap();
    let first = std::fs::read_to_string(&file).unwrap();
    settings.save(&file).unwrap();
    let second = std::fs::read_to_string(&file).unwrap();

    assert_eq!(first, second);
    let text = second;
    assert_eq!(text.lines().filter(|l| l.starts_with("# WavCraft settings")).count(), 1);
    assert_eq!(text.matches("# session_folder:").count(), 1);
    assert_eq!(text.matches(COMMENT).count(), 1);
    assert!(text.contains("multitrack_track_height = 200\n"));
    assert!(text.contains("video_overlay_size = 12\n"));
}
