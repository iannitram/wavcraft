//! Disk-space refusal, mid-open disk-full cleanup, and OS free-space query tests.

use std::sync::atomic::AtomicBool;

use soundcraft_audio_io::{BitDepth, FileFormat};
use wavcraft_core::io::{OpenError, OpenOptions, open};
use wavcraft_core::space::{self, store_bytes};
use wavcraft_core::store::StoreOptions;

use super::{TempDir, open_with_free, write_file};

#[test]
fn too_little_room_is_refused_with_a_clear_message_and_unknown_room_is_not() {
    let dir = TempDir::new("refuse");
    let root = TempDir::new("refuse-sessions");
    let path = write_file(&dir.0, "s.wav", FileFormat::Wav, BitDepth::Int16, 2, 50_000);
    let needed = store_bytes(50_000, 2, 2);

    let err = open_with_free(&path, &root.0, Some(needed - 1)).unwrap_err();
    assert_eq!(err, OpenError::NoSpace { needed, free: needed - 1, folder: root.0.clone(), estimated: false });
    let msg = err.to_string();
    for part in [
        space::format_bytes(needed).as_str(),
        &space::format_bytes(needed - 1),
        &root.0.display().to_string(),
        "WAVCRAFT_SESSION_DIR",
        "Session Folder",
    ] {
        assert!(msg.contains(part), "the message names {part:?}: {msg}");
    }
    assert!(root.is_empty());

    // Exactly enough opens; an unknown free space opens (the check is skipped).
    assert!(open_with_free(&path, &root.0, Some(needed)).is_ok());
    assert!(open_with_free(&path, &root.0, None).is_ok());
    assert!(root.is_empty(), "documents dropped, their session folders gone");
}

#[test]
fn a_disk_that_fills_up_part_way_gives_an_error_and_leaves_nothing() {
    let dir = TempDir::new("full");
    let root = TempDir::new("full-sessions");
    // 300,000 stereo frames is 1.2 MB stored as 16-bit; the store may take 1 MB.
    for (name, format) in [("big.wav", FileFormat::Wav), ("big.flac", FileFormat::Flac)] {
        let path = write_file(&dir.0, name, format, BitDepth::Int16, 2, 300_000);
        let opts = OpenOptions {
            sessions_root: Some(root.0.clone()),
            store: StoreOptions { max_bytes: Some(1 << 20), ..StoreOptions::default() },
            free_space: Some(|_| Some(u64::MAX)),
            ..OpenOptions::default()
        };
        let err = open(&path, &opts, &mut |_| {}, &AtomicBool::new(false)).unwrap_err();
        assert_eq!(err, OpenError::DiskFull { folder: root.0.clone() }, "{name}");
        assert!(err.to_string().contains("WAVCRAFT_SESSION_DIR"), "{name}: {err}");
        assert!(root.is_empty(), "{name}: the partial session is gone");
    }
}

#[test]
fn the_real_free_space_is_known_for_the_temp_folder() {
    let free = space::free_space(&std::env::temp_dir());
    assert!(free.is_some_and(|f| f > 0), "{free:?}");
}
