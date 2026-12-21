//! Tests for session directory probe safety and validation.

use super::check_folder;
use std::path::PathBuf;

/// Returns a unique temporary directory path for a test case.
fn unique_folder(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    std::env::temp_dir().join(format!("wavcraft-q371-{tag}-{}-{nanos}", std::process::id()))
}

#[cfg(unix)]
#[test]
fn q371_symlink_at_old_probe_name_keeps_its_target() -> Result<(), String> {
    let folder = unique_folder("symlink");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let victim = folder.join("recording.wav");
    std::fs::write(&victim, b"KEEP-ME-0123456789").map_err(|e| e.to_string())?;
    let probe = folder.join(format!(".wavcraft-write-test-{}", std::process::id()));
    std::os::unix::fs::symlink(&victim, &probe).map_err(|e| e.to_string())?;

    let meta = std::fs::symlink_metadata(&probe).map_err(|e| e.to_string())?;
    assert!(meta.file_type().is_symlink(), "FIXTURE CHECK: probe path is not a symlink");
    let target = std::fs::read_link(&probe).map_err(|e| e.to_string())?;
    assert_eq!(target, victim, "FIXTURE CHECK: symlink does not point to the victim");
    let before = std::fs::read(&victim).map_err(|e| e.to_string())?;
    assert_eq!(before, b"KEEP-ME-0123456789".to_vec(), "FIXTURE CHECK: victim does not hold the 18 bytes");

    assert_eq!(check_folder(&folder), Ok(()));
    let after = std::fs::read(&victim).map_err(|e| e.to_string())?;
    assert_eq!(after, b"KEEP-ME-0123456789".to_vec());
    let _ = std::fs::remove_dir_all(&folder);
    Ok(())
}

#[test]
fn q371_regular_file_at_old_probe_name_is_not_overwritten() -> Result<(), String> {
    let folder = unique_folder("regular");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let file = folder.join(format!(".wavcraft-write-test-{}", std::process::id()));
    std::fs::write(&file, b"KEEP-ME-0123456789").map_err(|e| e.to_string())?;
    let before = std::fs::read(&file).map_err(|e| e.to_string())?;
    assert_eq!(before, b"KEEP-ME-0123456789".to_vec(), "FIXTURE CHECK: file does not hold the 18 bytes");

    assert_eq!(check_folder(&folder), Ok(()));
    let after = std::fs::read(&file).map_err(|e| e.to_string())?;
    assert_eq!(after, b"KEEP-ME-0123456789".to_vec());
    let _ = std::fs::remove_dir_all(&folder);
    Ok(())
}

#[test]
fn q371_empty_folder_passes_and_leaves_no_probe() -> Result<(), String> {
    let folder = unique_folder("empty");
    assert_eq!(check_folder(&folder), Ok(()));
    let mut count = 0;
    for entry in std::fs::read_dir(&folder).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.file_name().to_string_lossy().starts_with(".wavcraft-write-test-") {
            count += 1;
        }
    }
    assert_eq!(count, 0);
    let _ = std::fs::remove_dir_all(&folder);
    Ok(())
}
