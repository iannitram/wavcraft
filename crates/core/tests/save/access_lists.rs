//! A save keeps the target's POSIX access list (Linux).

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

use wavcraft_core::save::{SampleType, save_wav, write_file_atomic};
use wavcraft_core::store::BLOCK_FRAMES;

use super::{TempDir, doc_from, exact};

/// A POSIX access list: the owner reads and writes, user 54321 reads, the group and others get
/// nothing. A file that has it shows mode 0640, the group bits being the list's mask.
fn one_reader_acl() -> Vec<u8> {
    let mut acl = 2u32.to_le_bytes().to_vec();
    for (tag, perm, id) in [(0x01u16, 6u16, u32::MAX), (0x02, 4, 54_321), (0x04, 0, u32::MAX), (0x10, 4, u32::MAX), (0x20, 0, u32::MAX)] {
        acl.extend_from_slice(&tag.to_le_bytes());
        acl.extend_from_slice(&perm.to_le_bytes());
        acl.extend_from_slice(&id.to_le_bytes());
    }
    acl
}

/// A file with permission bits `mode`.
fn file_with(path: &Path, mode: u32) {
    fs::write(path, b"the original bytes").unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// The permission bits of the file at `path`.
fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().mode() & 0o7777
}

/// The access list of the file at `path`, if it has one.
fn acl_of(path: &Path) -> Option<Vec<u8>> {
    let mut buf = [0u8; 256];
    rustix::fs::getxattr(path, "system.posix_acl_access", &mut buf[..]).ok().map(|n| buf[..n].to_vec())
}

#[test]
fn a_save_keeps_the_access_list_and_takes_none_from_the_folder() {
    let t = TempDir::new("acl");
    let doc = doc_from(&t.0.join("store"), &exact(16, BLOCK_FRAMES));
    let listed = t.0.join("listed.wav");
    file_with(&listed, 0o600);
    let set = |path: &Path, name: &str| rustix::fs::setxattr(path, name, &one_reader_acl(), rustix::fs::XattrFlags::empty());
    // A file system without access lists has nothing to keep.
    if set(&listed, "system.posix_acl_access").is_err() {
        return;
    }
    save_wav(&doc, &listed, SampleType::Int16, &mut |_| {}).unwrap();
    assert_eq!((acl_of(&listed), mode(&listed)), (Some(one_reader_acl()), 0o640));
    // Only the owner: the list goes, and its mask does not become the group's bits.
    write_file_atomic(&listed, b"private", true).unwrap();
    assert_eq!((acl_of(&listed), mode(&listed)), (None, 0o600));

    let folder = t.0.join("shared");
    fs::create_dir(&folder).unwrap();
    let plain = folder.join("plain.wav");
    file_with(&plain, 0o640);
    set(&folder, "system.posix_acl_default").unwrap();
    save_wav(&doc, &plain, SampleType::Int16, &mut |_| {}).unwrap();
    assert_eq!((acl_of(&plain), mode(&plain)), (None, 0o640), "the folder's list adds no reader");
}
