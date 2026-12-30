//! Tests for journal-protected sessions and the default sessions root.

use super::*;

/// Card wav-c-86-b (#86, v1 item I4): `has_journal` sees either journal file name.
#[test]
fn c86b_has_journal_sees_the_journal_or_the_half_written_one() {
    let t = TempDir::new("has-journal");
    let dir = session(&t.0, "3333333333333333", Some(&dead_lock()));
    assert!(!has_journal(&dir), "a pack and a lock are not a journal");
    std::fs::write(dir.join(JOURNAL_TMP), b"half").unwrap();
    assert!(has_journal(&dir));
    std::fs::remove_file(dir.join(JOURNAL_TMP)).unwrap();
    std::fs::write(dir.join(JOURNAL_FILE), b"whole").unwrap();
    assert!(has_journal(&dir));
    assert!(!has_journal(&t.0.join("not-there")), "a missing folder has none");
}

/// Card wav-c-86-b: a dead run's session with a journal may hold work to recover: it is not
/// stale, and the sweep keeps it, whether the journal is whole or half-written.
#[test]
fn c86b_a_dead_session_with_a_journal_is_never_swept() {
    let t = TempDir::new("journaled");
    let whole = session(&t.0, "4444444444444444", Some(&dead_lock()));
    std::fs::write(whole.join(JOURNAL_FILE), b"whole").unwrap();
    let half = session(&t.0, "5555555555555555", Some(&dead_lock()));
    std::fs::write(half.join(JOURNAL_TMP), b"half").unwrap();
    assert_eq!(stale_sessions(&t.0), Vec::new());
    assert_eq!(sweep_stale_sessions(Some(&t.0)), 0);
    assert!(whole.join(JOURNAL_FILE).exists());
    assert!(half.join(JOURNAL_TMP).exists());
    assert!(whole.join("pack-0001.f32").exists() && half.join("pack-0001.f32").exists());
}

/// Card wav-c-86-b: beside a journaled session, a dead session without one is still swept.
#[test]
fn c86b_only_the_session_without_a_journal_is_swept() {
    let t = TempDir::new("mixed");
    let kept = session(&t.0, "6666666666666666", Some(&dead_lock()));
    std::fs::write(kept.join(JOURNAL_FILE), b"whole").unwrap();
    let gone = session(&t.0, "7777777777777777", Some(&dead_lock()));
    let found = stale_sessions(&t.0);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].dir.clone(), found[0].pid), (gone.clone(), DEAD_PID));
    assert!(sweep_stale_sessions(Some(&t.0)) >= 4096);
    assert!(!gone.exists());
    assert!(kept.join(JOURNAL_FILE).exists());
}

/// S5.6 (#1698): the default session root is not in the system cache folder, where OS temp and
/// cache cleaners delete: it is `<local app data>/wavcraft/sessions`, the folder `machine_id()`
/// keeps its file in. On Windows the cache folder is the local app data folder itself, so the old
/// and the new root are the same path there and this passes before and after the move; it bites
/// on macOS and Linux, where it is checked.
#[test]
fn default_sessions_root_is_not_under_the_cache_or_temp_dir() {
    let root = wavcraft_core::store::default_sessions_root();
    let Some(data) = dirs::data_local_dir() else { return };
    assert_eq!(root, data.join("wavcraft").join("sessions"), "the default root is not the wavcraft folder in local app data");
    let temp = std::env::temp_dir();
    assert!(!root.starts_with(&temp), "{} is under the temp folder {}", root.display(), temp.display());
    if let Some(cache) = dirs::cache_dir().filter(|c| *c != data) {
        assert!(!root.starts_with(&cache), "{} is under the cache folder {}", root.display(), cache.display());
    }
}

/// S5.6 (#1698): the sweep's safety rules hold at the new root too: a store made without a chosen
/// folder lands under `default_sessions_root()`, and a session this process holds open there is
/// never stale, so the start-up sweep cannot remove it. The sweep itself is not run here: on a
/// real machine the default root may hold real sessions.
// guard: already true - store and sweep share default_sessions_root(); keeps them together after the move
#[test]
fn a_live_session_under_the_default_root_is_never_swept() {
    let root = wavcraft_core::store::default_sessions_root();
    let store = Store::create_session(None, StoreOptions::default()).unwrap();
    let dir = store.dir().to_path_buf();
    assert!(dir.starts_with(&root), "{} is not under the default root {}", dir.display(), root.display());
    assert!(stale_sessions(&root).iter().all(|s| s.dir != dir), "the live session {} was listed as stale", dir.display());
    drop(store);
    assert!(!dir.exists(), "the session folder is cleaned up when the store ends");
}
