//! Round-trip save/open, relative-path storage, and edited-source tests.

use super::*;

#[test]
fn a_mono_file_on_a_stereo_track_and_a_stereo_file_on_a_mono_track_reopen_online() {
    let root = scratch("fit");
    write_wav(&root.join("voice.wav"), &tone(48_000, 0.5, 1, 0.05));
    write_wav(&root.join("music.wav"), &tone(44_100, 0.5, 2, 0.07));
    let mut m = Multitrack::new("Fit", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let st = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    let mo = m.add_track(None, 1).unwrap_or_else(|e| panic!("{e}"));
    m.add_clip_file(st, &root.join("voice.wav"), 0.0).unwrap_or_else(|e| panic!("{e}"));
    m.add_clip_file(mo, &root.join("music.wav"), 0.0).unwrap_or_else(|e| panic!("{e}"));
    let r = m.save_to(&root.join("fit.wcsession")).unwrap_or_else(|e| panic!("{e}"));
    let (back, msgs) = Multitrack::open_from(&r.path).unwrap_or_else(|e| panic!("{e}"));
    assert!(msgs.is_empty(), "{msgs:?}");
    assert!(back.offline_sources().is_empty());
    for s in &back.session.sources {
        let (x, y) = (back.session.pool.get(s.id), m.session.pool.get(s.id));
        assert_eq!(x.map(|a| a.buffer.channels.clone()), y.map(|a| a.buffer.channels.clone()), "audio for {}", s.name);
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_session_round_trips_with_clips_gains_and_settings() {
    let root = scratch("rt");
    let mut m = build(&root);
    let report = m.save_to(&root.join("proj/demo")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report.path, root.join("proj/demo.wcsession"));
    assert_eq!((report.exported, report.offline), (1, 0), "the buffer clip has no file, so it is written beside the session");
    let (back, msgs) = Multitrack::open_from(&report.path).unwrap_or_else(|e| panic!("{e}"));
    assert!(msgs.is_empty(), "{msgs:?}");
    assert_eq!(back.state_json(), m.state_json());
    assert_eq!(back.session.tracks, m.session.tracks, "tracks, clips, gains, mute and volume are all kept");
    assert!(back.offline_sources().is_empty());
    for s in &back.session.sources {
        let (x, y) = (back.session.pool.get(s.id), m.session.pool.get(s.id));
        assert_eq!(x.map(|a| a.buffer.channels.clone()), y.map(|a| a.buffer.channels.clone()), "audio for {}", s.name);
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_file_stores_relative_paths_and_is_owner_only() {
    let root = scratch("rel");
    let mut m = build(&root);
    let r = m.save_to(&root.join("demo.wcsession")).unwrap_or_else(|e| panic!("{e}"));
    let text = std::fs::read_to_string(&r.path).unwrap_or_else(|e| panic!("{e}"));
    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    let paths: Vec<_> = v["sources"].as_array().unwrap_or(&vec![]).iter().filter_map(|s| s["path"].as_str().map(String::from)).collect();
    assert!(paths.contains(&"media/a.wav".to_string()), "{paths:?}");
    assert!(paths.iter().any(|p| p.starts_with("demo-media/")), "{paths:?}");
    assert!(!text.contains(&root.to_string_lossy().into_owned()), "no absolute path of this folder in the file");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&r.path).map(|m| m.permissions().mode() & 0o777).unwrap_or(0);
        assert_eq!(mode, 0o600);
    }
    assert!(crate::save::temp_files(&r.path).is_empty(), "no temporary file is left");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_edited_file_source_is_saved_with_its_new_audio_not_the_old_file() {
    let root = scratch("edit");
    let mut m = build(&root);
    let a = m.track_ids()[0];
    let (_, src) = m.clip_source(a, 1).unwrap_or_else(|e| panic!("{e}"));
    let mut audio = m.source_buffer(src).unwrap_or_else(|e| panic!("{e}"));
    for ch in &mut audio.channels {
        ch.truncate(24_000);
    }
    audio.channels[0][0] = 0.75;
    m.replace_source_audio(src, audio).unwrap_or_else(|e| panic!("{e}"));
    let r = m.save_to(&root.join("edit.wcsession")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((r.exported, r.offline), (2, 0), "the edited file and the buffer clip are both written");
    let (back, msgs) = Multitrack::open_from(&r.path).unwrap_or_else(|e| panic!("{e}"));
    assert!(msgs.is_empty() && back.offline_sources().is_empty(), "{msgs:?}");
    let (_, back_src) = back.clip_source(a, 1).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(back_src, src);
    assert_eq!(back.session.source(src).map(|s| s.frames), Some(24_000));
    assert_eq!(back.session.track(a).map(|t| t.clips()[0].length), Some(24_000), "the clip is trimmed to the new audio");
    assert_eq!(back.source_buffer(src).map(|b| (b.frames(), b.channels[0][0])), Ok((24_000, 0.75)));
    let _ = std::fs::remove_dir_all(&root);
}
