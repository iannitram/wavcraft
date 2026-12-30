//! Additional session cleanup protection tests.

use super::*;

#[test]
fn a_session_offered_for_recovery_is_never_removed() {
    let t = TempDir::new("recoverable");
    let good = recoverable(&t.0);
    let half = dead(&t.0);
    std::fs::write(half.join(JOURNAL_TMP), b"half").unwrap();
    let damaged = dead(&t.0);
    std::fs::write(damaged.join(JOURNAL_FILE), b"garbage").unwrap();
    for d in [&good, &half, &damaged] {
        age(d, 400);
    }
    assert_eq!(recoverable_sessions(&t.0).len(), 3, "all three are held back from sweeping (two of them unreadable, kept not deleted)");
    let u = usage(&t.0, 30, now());
    assert_eq!((u.sessions, u.recoverable, u.removable), (3, 3, 0), "{u:?}");
    assert_eq!(cleanup(&t.0, 1, now()).removed, 0);
    let before = std::fs::read(good.join(JOURNAL_FILE)).unwrap();
    assert!(good.exists() && half.exists() && damaged.exists());
    assert_eq!(std::fs::read(good.join(JOURNAL_FILE)).unwrap(), before, "the journal is untouched");
}

#[test]
fn what_this_machine_cannot_vouch_for_is_left_alone() {
    let t = TempDir::new("foreign");
    let mk = |name: &str, lock: Option<String>| {
        let dir = t.0.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        if let Some(l) = lock {
            std::fs::write(dir.join(LOCK_FILE), l).unwrap();
            std::fs::write(dir.join(HELD_FILE), b"").unwrap();
        }
        std::fs::write(dir.join("pack-0001.f32"), vec![0u8; 4096]).unwrap();
        age(&dir, 400);
        dir
    };
    let host = this_host();
    let other = mk("0123456789abcdef", Some(format!("pid=4000000000\nhost={host}\nmachine={}\napp=wavcraft 0.1.0\n", "f".repeat(32))));
    let not_wavcraft = mk("1123456789abcdef", Some(format!("pid=4000000000\nhost={host}\nmachine={}\napp=other\n", machine_id())));
    let no_lock = mk("2123456789abcdef", None);
    let not_a_session = mk("my-own-folder", Some(format!("pid=4000000000\nhost={host}\nmachine={}\napp=wavcraft 0.1.0\n", machine_id())));
    assert_eq!(cleanup(&t.0, 1, now()).removed, 0);
    for d in [other, not_wavcraft, no_lock, not_a_session] {
        assert!(d.exists(), "{} stays", d.display());
    }
}

#[test]
fn an_unreadable_age_or_a_missing_folder_removes_nothing() {
    let t = TempDir::new("odd");
    assert_eq!(cleanup(&t.0.join("not-there"), 1, now()).removed, 0);
    assert_eq!(usage(&t.0.join("not-there"), 1, now()).sessions, 0);
    // A clock set back (the files look newer than now) counts as no age.
    let d = dead(&t.0);
    age(&d, 100);
    let earlier = SystemTime::now() - Duration::from_secs(200 * 86_400);
    assert!(removable(&t.0, 30, earlier).is_empty());
    assert!(d.exists());
}
