//! Offline media, moved session folders, save failure, and validation tests.

use super::*;

#[test]
fn missing_media_opens_offline_with_a_message() {
    let root = scratch("off");
    let mut m = build(&root);
    let r = m.save_to(&root.join("demo.wcsession")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::remove_file(root.join("media/a.wav")).unwrap_or_else(|e| panic!("{e}"));
    let (back, msgs) = Multitrack::open_from(&r.path).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(msgs.len(), 1, "{msgs:?}");
    assert!(msgs[0].contains("offline") && msgs[0].contains("a.wav"), "{msgs:?}");
    assert_eq!(back.clip_count(), 2, "the clips stay");
    assert_eq!(back.offline_sources().len(), 1);
    let offline: Vec<_> = back.session.tracks.iter().flat_map(|t| t.clips().to_vec()).filter(|c| back.clip_offline(c)).collect();
    assert_eq!(offline.len(), 1);
    // Saving it again keeps the offline source by its path, and the file comes back when relinked in place.
    let mut back = back;
    back.save_to(&r.path).unwrap_or_else(|e| panic!("{e}"));
    write_wav(&root.join("media/a.wav"), &tone(48_000, 1.0, 2, 0.05));
    let (again, msgs) = Multitrack::open_from(&r.path).unwrap_or_else(|e| panic!("{e}"));
    assert!(msgs.is_empty() && again.offline_sources().is_empty(), "{msgs:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_changed_file_is_offline_not_wrong_audio() {
    let root = scratch("chg");
    let mut m = build(&root);
    let r = m.save_to(&root.join("demo.wcsession")).unwrap_or_else(|e| panic!("{e}"));
    write_wav(&root.join("media/a.wav"), &tone(48_000, 2.0, 2, 0.05));
    let (back, msgs) = Multitrack::open_from(&r.path).unwrap_or_else(|e| panic!("{e}"));
    assert!(msgs.len() == 1 && msgs[0].contains("changed"), "{msgs:?}");
    assert_eq!(back.offline_sources().len(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn relative_paths_still_resolve_after_the_session_folder_moves() {
    let root = scratch("mv");
    let mut m = build(&root);
    // Media next to the session, so the whole folder is self-contained.
    std::fs::create_dir_all(root.join("proj")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::rename(root.join("media"), root.join("proj/media")).unwrap_or_else(|e| panic!("{e}"));
    let mut m2 = {
        // Rebuild against the new place so the stored path is under the session folder.
        let mut x = Multitrack::new("Demo", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
        let a = x.add_track(Some("Music"), 2).unwrap_or_else(|e| panic!("{e}"));
        x.add_clip_file(a, &root.join("proj/media/a.wav"), 1.5).unwrap_or_else(|e| panic!("{e}"));
        x
    };
    let _ = &mut m;
    let r = m2.save_to(&root.join("proj/demo.wcsession")).unwrap_or_else(|e| panic!("{e}"));
    let moved = root.join("elsewhere/deeper/renamed-folder");
    std::fs::create_dir_all(moved.parent().unwrap_or(&root)).unwrap_or_else(|e| panic!("{e}"));
    std::fs::rename(root.join("proj"), &moved).unwrap_or_else(|e| panic!("{e}"));
    assert!(!r.path.exists());
    let (back, msgs) = Multitrack::open_from(&moved.join("demo.wcsession")).unwrap_or_else(|e| panic!("{e}"));
    assert!(msgs.is_empty(), "{msgs:?}");
    assert!(back.offline_sources().is_empty());
    assert_eq!(back.clip_count(), 1);
    assert!(back.session.sources[0].path.starts_with(&moved.to_string_lossy().into_owned()), "{}", back.session.sources[0].path);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_failed_save_leaves_the_old_file_and_no_temporary() {
    let root = scratch("fail");
    let mut m = build(&root);
    let r = m.save_to(&root.join("demo.wcsession")).unwrap_or_else(|e| panic!("{e}"));
    let before = std::fs::read(&r.path).unwrap_or_else(|e| panic!("{e}"));
    // The target is a folder, so the rename cannot replace it.
    let blocked = root.join("blocked.wcsession");
    std::fs::create_dir_all(blocked.join("x")).unwrap_or_else(|e| panic!("{e}"));
    assert!(m.save_to(&blocked).is_err());
    assert!(crate::save::temp_files(&blocked).is_empty());
    assert_eq!(std::fs::read(&r.path).unwrap_or_default(), before);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn bad_files_are_refused_with_a_message() {
    let root = scratch("bad");
    assert!(Multitrack::open_from(&root.join("nope.wcsession")).is_err());
    std::fs::write(root.join("junk.wcsession"), "not json").unwrap_or_else(|e| panic!("{e}"));
    let e = Multitrack::open_from(&root.join("junk.wcsession")).err().map(|e| e.0).unwrap_or_default();
    assert!(e.contains("not a session"), "{e}");
    std::fs::write(root.join("future.wcsession"), r#"{"format_version": 9999}"#).unwrap_or_else(|e| panic!("{e}"));
    assert!(Multitrack::open_from(&root.join("future.wcsession")).is_err());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn relative_path_goes_up_a_few_folders_and_gives_up_far_away() {
    assert_eq!(relative_path(Path::new("/a/b"), Path::new("/a/b/c/d.wav")).as_deref(), Some("c/d.wav"));
    assert_eq!(relative_path(Path::new("/a/b"), Path::new("/a/x/d.wav")).as_deref(), Some("../x/d.wav"));
    assert_eq!(relative_path(Path::new("/a/b/c/d/e"), Path::new("/x.wav")), None);
    assert_eq!(resolve_path(Path::new("/a/b"), "../x/d.wav"), PathBuf::from("/a/x/d.wav"));
}
