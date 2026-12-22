//! A save keeps the target's permission bits and saves through a symbolic link (Unix).

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, chown, symlink};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

use wavcraft_core::save::{SampleType, save_wav, save_wav_failing_after, temp_files, write_file_atomic};
use wavcraft_core::store::BLOCK_FRAMES;

use super::{TempDir, doc_from, exact};

const OLD: &[u8] = b"the original bytes";

/// A file of [`OLD`] with permission bits `mode`.
fn file_with(path: &Path, mode: u32) {
    fs::write(path, OLD).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// The permission bits of the file at `path` (links followed).
fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().mode() & 0o7777
}

/// Whether `path` itself is a symbolic link.
fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).unwrap().file_type().is_symlink()
}

#[test]
fn a_save_keeps_the_permission_bits_and_is_never_wider_while_writing() {
    let t = TempDir::new("modes");
    let doc = doc_from(&t.0.join("store"), &exact(16, 3 * BLOCK_FRAMES));
    for bits in [0o600, 0o640, 0o400, 0o664, 0o755] {
        let target = t.0.join(format!("m{bits:o}.wav"));
        file_with(&target, bits);
        let mut seen: Vec<u32> = Vec::new();
        save_wav(&doc, &target, SampleType::Int16, &mut |_| seen.extend(temp_files(&target).iter().map(|p| mode(p)))).unwrap();
        assert_eq!(mode(&target), bits, "{bits:o}");
        assert_ne!(fs::read(&target).unwrap(), OLD);
        assert!(!seen.is_empty() && seen.iter().all(|m| m & !0o600 == 0), "while writing {bits:o}: {seen:?}");
    }
}

#[test]
fn a_new_file_gets_the_bits_any_new_file_gets() {
    let t = TempDir::new("newmode");
    let doc = doc_from(&t.0.join("store"), &exact(16, BLOCK_FRAMES));
    fs::write(t.0.join("plain"), b"").unwrap();
    let target = t.0.join("new.wav");
    save_wav(&doc, &target, SampleType::Int16, &mut |_| {}).unwrap();
    assert_eq!(mode(&target), mode(&t.0.join("plain")));
}

#[test]
fn a_save_keeps_the_files_group() {
    let t = TempDir::new("group");
    let doc = doc_from(&t.0.join("store"), &exact(16, BLOCK_FRAMES));
    let target = t.0.join("shared.wav");
    file_with(&target, 0o640);
    // Only a privileged run can give a file a group it is not in; otherwise there is nothing to see.
    if chown(&target, None, Some(54_321)).is_err() {
        return;
    }
    save_wav(&doc, &target, SampleType::Int16, &mut |_| {}).unwrap();
    assert_eq!((fs::metadata(&target).unwrap().gid(), mode(&target)), (54_321, 0o640));
}

/// `dir/link.wav -> middle -> ../real/song.wav`: the link, the middle link and the real file.
fn chain(t: &TempDir) -> (PathBuf, PathBuf, PathBuf) {
    let (links, store) = (t.0.join("links"), t.0.join("real"));
    fs::create_dir_all(&links).unwrap();
    fs::create_dir_all(&store).unwrap();
    let real = store.join("song.wav");
    file_with(&real, 0o600);
    let (middle, link) = (links.join("middle"), links.join("link.wav"));
    symlink("../real/song.wav", &middle).unwrap();
    symlink("middle", &link).unwrap();
    (link, middle, real)
}

#[test]
fn a_save_through_a_link_writes_the_real_file_and_keeps_the_links() {
    let t = TempDir::new("through");
    let doc = doc_from(&t.0.join("store"), &exact(16, 3 * BLOCK_FRAMES));
    let (link, middle, real) = chain(&t);
    let (mut beside_real, mut beside_link) = (0, 0);
    let mut watch = |_| {
        beside_real += temp_files(&real).len();
        beside_link += temp_files(&link).len();
    };
    save_wav(&doc, &link, SampleType::Int16, &mut watch).unwrap();
    assert!(beside_real > 0 && beside_link == 0, "the temporary file is beside the real file");
    assert!(is_link(&link) && is_link(&middle) && !is_link(&real));
    assert_ne!(fs::read(&real).unwrap(), OLD);
    assert_eq!(mode(&real), 0o600);

    fs::write(&real, OLD).unwrap();
    assert!(save_wav_failing_after(&doc, &link, SampleType::Int24, BLOCK_FRAMES as u64).is_err());
    assert_eq!(fs::read(&real).unwrap(), OLD, "a failed save leaves the real file whole");
    assert!(temp_files(&real).is_empty());
}

#[test]
fn a_dangling_link_and_a_link_loop_are_refused_and_left_alone() {
    let t = TempDir::new("badlinks");
    let doc = doc_from(&t.0.join("store"), &exact(16, BLOCK_FRAMES));
    let dangling = t.0.join("dangling.wav");
    symlink("nowhere.wav", &dangling).unwrap();
    let (a, b) = (t.0.join("a.wav"), t.0.join("b.wav"));
    symlink("b.wav", &a).unwrap();
    symlink("a.wav", &b).unwrap();
    for (path, says) in [(&dangling, "does not exist"), (&a, "cannot be followed")] {
        let err = save_wav(&doc, path, SampleType::Int16, &mut |_| {}).unwrap_err().to_string();
        assert!(err.contains(says), "{err}");
        let err = write_file_atomic(path, b"text", false).unwrap_err().to_string();
        assert!(err.contains(says), "{err}");
        assert!(is_link(path) && temp_files(path).is_empty());
    }
    assert!(!t.0.join("nowhere.wav").exists());
}

#[test]
fn write_file_atomic_keeps_bits_and_follows_links_too() {
    let t = TempDir::new("bytes");
    let (link, _, real) = chain(&t);
    write_file_atomic(&link, b"new", false).unwrap();
    assert_eq!((fs::read(&real).unwrap(), mode(&real), is_link(&link)), (b"new".to_vec(), 0o600, true));
    // Owner-only stays owner-only over a file others could read.
    let open = t.0.join("open.json");
    file_with(&open, 0o644);
    write_file_atomic(&open, b"new", true).unwrap();
    assert_eq!(mode(&open), 0o600);
}

#[test]
fn a_link_to_something_that_is_not_a_file_is_refused() {
    let t = TempDir::new("notfile");
    let doc = doc_from(&t.0.join("store"), &exact(16, BLOCK_FRAMES));
    let socket = t.0.join("s");
    let _listener = UnixListener::bind(&socket).unwrap();
    let link = t.0.join("link.wav");
    symlink("s", &link).unwrap();
    let err = save_wav(&doc, &link, SampleType::Int16, &mut |_| {}).unwrap_err().to_string();
    assert!(err.contains("not a file"), "{err}");
    assert!(is_link(&link) && !fs::metadata(&socket).unwrap().is_file());
}
