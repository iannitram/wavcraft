//! Stale-session sweep protection, live-lock safety, damaged-journal preservation, and discard.

use wavcraft_core::autosave::{JOURNAL_FILE, JOURNAL_TMP, RecoverError, Snapshot, discard, recover, recoverable_sessions, write_journal};
use wavcraft_core::store::{Store, stale_sessions, sweep_stale_sessions};

use super::{TempDir, all_files, crashed, edited, opts};

#[test]
fn the_sweep_never_removes_a_session_that_can_be_recovered() {
    let t = TempDir::new("sweep");
    let (dir, _, _) = crashed(&t.0, 30_000, 1 << 20, 5_000);
    // Another crashed run that never made a journal: nothing to recover, swept as before.
    let s = Store::create_session(Some(&t.0), opts(1 << 20)).unwrap();
    let other = s.dir().to_path_buf();
    drop(s);
    assert_eq!(stale_sessions(&t.0).len(), 1);
    sweep_stale_sessions(Some(&t.0));
    assert!(dir.exists(), "the session with a journal stays");
    assert!(!other.exists(), "the one without goes");
    // A damaged journal, a half-written one: still kept.
    std::fs::write(dir.join(JOURNAL_FILE), b"garbage").unwrap();
    sweep_stale_sessions(Some(&t.0));
    assert!(dir.exists());
    std::fs::remove_file(dir.join(JOURNAL_FILE)).unwrap();
    std::fs::write(dir.join(JOURNAL_TMP), b"half").unwrap();
    sweep_stale_sessions(Some(&t.0));
    assert!(dir.exists(), "a half-written journal alone also protects the folder");
}

#[test]
fn a_live_session_is_neither_swept_nor_recoverable() {
    let t = TempDir::new("live");
    let s = Store::create_session(Some(&t.0), opts(1 << 20)).unwrap();
    let h = edited(&s, 30_000, 5_000);
    write_journal(&s, &Snapshot::of(&h)).unwrap();
    assert!(recoverable_sessions(&t.0).is_empty());
    assert!(stale_sessions(&t.0).is_empty());
    assert_eq!(sweep_stale_sessions(Some(&t.0)), 0);
    assert!(matches!(recover(s.dir(), opts(1 << 20)), Err(RecoverError::InUse(_))));
    assert!(matches!(discard(s.dir()), Err(RecoverError::InUse(_))));
    assert!(s.dir().join(JOURNAL_FILE).exists());
}

#[test]
fn a_damaged_journal_is_refused_and_every_file_stays() {
    let t = TempDir::new("damaged");
    let (dir, _, _) = crashed(&t.0, 30_000, 100_000, 5_000);
    let good = std::fs::read(dir.join(JOURNAL_FILE)).unwrap();
    for (what, bad) in [
        ("flipped byte", {
            let mut b = good.clone();
            let i = b.len() / 2;
            b[i] ^= 1;
            b
        }),
        ("cut short", good[..good.len() - 20].to_vec()),
        ("empty", Vec::new()),
    ] {
        std::fs::write(dir.join(JOURNAL_FILE), &bad).unwrap();
        let before = all_files(&dir);
        let e = recover(&dir, opts(100_000)).err().unwrap_or_else(|| panic!("{what}: recovered"));
        assert!(matches!(e, RecoverError::Journal(_)), "{what}: {e}");
        assert_eq!(all_files(&dir), before, "{what}: files changed");
        let found = recoverable_sessions(&t.0);
        assert_eq!(found.len(), 1);
        assert!(found[0].info.is_err(), "{what}");
    }
}

#[test]
fn a_journal_that_does_not_fit_its_packs_deletes_nothing() {
    let t = TempDir::new("missing-pack");
    let (dir, _, _) = crashed(&t.0, 100_000, 70_000, 5_000);
    let mut packs: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("pack-")).collect();
    packs.sort_by_key(std::fs::DirEntry::file_name);
    assert!(packs.len() >= 2, "the test wants several packs");
    // Truncate the last pack: some block now runs past its end.
    let last = packs.last().unwrap().path();
    let len = std::fs::metadata(&last).unwrap().len();
    std::fs::OpenOptions::new().write(true).open(&last).unwrap().set_len(len / 2).unwrap();
    let before = all_files(&dir);
    let e = recover(&dir, opts(70_000)).err().expect("a truncated pack is refused");
    assert!(matches!(e, RecoverError::Journal(_)), "{e}");
    assert_eq!(all_files(&dir), before, "a failed recovery changes no file (no pack is deleted as the handles drop)");
}

#[test]
fn discard_removes_only_what_the_owner_chose() {
    let t = TempDir::new("discard");
    let (a, _, _) = crashed(&t.0, 30_000, 1 << 20, 5_000);
    let (b, _, _) = crashed(&t.0, 30_000, 1 << 20, 5_000);
    discard(&a).unwrap();
    assert!(!a.exists() && b.exists());
    // Not a session: refused.
    let plain = t.0.join("0123456789abcdef");
    std::fs::create_dir_all(&plain).unwrap();
    assert!(matches!(discard(&plain), Err(RecoverError::NotOurs(_))));
    assert!(plain.exists());
}
