//! Tests for stale session detection, live locks, and host/machine filtering.

use super::*;

#[test]
fn a_folder_left_by_a_dead_run_is_stale_and_is_removed() {
    let t = TempDir::new("dead");
    let dead =
        session(&t.0, "0123456789abcdef", Some(&format!("pid={DEAD_PID}\nhost={}\nmachine={}\napp=wavcraft 0.1.0\n", this_host(), machine_id())));
    let found = stale_sessions(&t.0);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].dir.clone(), found[0].pid), (dead.clone(), DEAD_PID));
    assert!(found[0].bytes >= 4096);
    let freed = sweep_stale_sessions(Some(&t.0));
    assert!(freed >= 4096);
    assert!(!dead.exists());
}

#[test]
fn a_live_store_is_never_swept() {
    let t = TempDir::new("live");
    // A real store made by this process: its lock file names this pid.
    let store = Store::create_session(Some(&t.0), StoreOptions { keep: true, ..StoreOptions::default() }).unwrap();
    assert!(stale_sessions(&t.0).is_empty());
    assert_eq!(sweep_stale_sessions(Some(&t.0)), 0);
    assert_eq!(std::fs::read_dir(&t.0).unwrap().count(), 1);
    drop(store);
}

#[test]
fn folders_that_are_not_wavcraft_sessions_are_left_alone() {
    let t = TempDir::new("others");
    let dead_lock = format!("pid={DEAD_PID}\nhost={}\napp=wavcraft 0.1.0\n", this_host());
    let keep = [
        // not a session id
        session(&t.0, "my-recordings", Some(&dead_lock)),
        session(&t.0, "0123456789ABCDEFG", Some(&dead_lock)),
        // a session id, but no lock file (mid-creation, or not ours)
        session(&t.0, "fedcba9876543210", None),
        // another program's lock file
        session(&t.0, "00000000000000aa", Some(&format!("pid={DEAD_PID}\nhost={}\napp=soundcraft 0.9\n", this_host()))),
        // a dead pid, but on ANOTHER machine (a shared session folder): its pid means nothing here
        session(&t.0, "00000000000000cc", Some(&format!("pid={DEAD_PID}\nhost=some-other-mac\napp=wavcraft 0.1.0\n"))),
        // an older lock without a host: whose machine it was can't be told, so it stays
        session(&t.0, "00000000000000dd", Some(&format!("pid={DEAD_PID}\napp=wavcraft 0.1.0\n"))),
        // a lock file without a pid
        session(&t.0, "00000000000000bb", Some("app=wavcraft 0.1.0\n")),
        // this machine's id, but a session from before session.held (no lock to test): stays
        session_without_held(
            &t.0,
            "00000000000000ee",
            &format!("pid={DEAD_PID}\nhost={}\nmachine={}\napp=wavcraft 0.1.0\n", this_host(), machine_id()),
        ),
    ];
    let loose = t.0.join("0123456789abcdee");
    std::fs::write(&loose, b"a file, not a folder").unwrap();
    assert!(stale_sessions(&t.0).is_empty());
    assert_eq!(sweep_stale_sessions(Some(&t.0)), 0);
    for k in keep.iter().chain([&loose]) {
        assert!(k.exists(), "{} was removed", k.display());
    }
}

#[test]
fn a_missing_root_is_nothing_to_sweep() {
    let t = TempDir::new("missing");
    assert_eq!(sweep_stale_sessions(Some(&t.0.join("not-there"))), 0);
}

#[test]
fn a_store_records_this_machine_in_its_lock() {
    let t = TempDir::new("host");
    let store = Store::create_session(Some(&t.0), StoreOptions { keep: true, ..StoreOptions::default() }).unwrap();
    let dir = std::fs::read_dir(&t.0).unwrap().next().unwrap().unwrap().path();
    let lock = std::fs::read_to_string(dir.join(LOCK_FILE)).unwrap();
    assert!(!this_host().is_empty(), "this machine has a name");
    assert!(lock.lines().any(|l| l == format!("host={}", this_host())), "{lock}");
    assert!(machine_id().len() == 32 && lock.lines().any(|l| l == format!("machine={}", machine_id())), "{lock}");
    // Its session.held is locked while the store lives, and free once it is gone.
    let held = std::fs::OpenOptions::new().read(true).write(true).open(dir.join(HELD_FILE)).unwrap();
    assert!(held.try_lock().is_err(), "held by the live store");
    drop(store);
    assert!(held.try_lock().is_ok(), "released when the store ends");
}

/// Codex review CX-W3 (2026-10-19): a session whose lock file is held open and locked by a
/// running program is never swept, whatever its pid looks like (a renamed program, a reused pid).
#[test]
fn cx_w3_a_session_whose_lock_is_held_is_never_swept() {
    let t = TempDir::new("held");
    let dir =
        session(&t.0, "1111111111111111", Some(&format!("pid={DEAD_PID}\nhost={}\nmachine={}\napp=wavcraft 0.1.0\n", this_host(), machine_id())));
    let held = std::fs::OpenOptions::new().read(true).write(true).open(dir.join(HELD_FILE)).unwrap();
    held.try_lock().unwrap();
    assert!(stale_sessions(&t.0).is_empty(), "a locked session is live");
    assert_eq!(sweep_stale_sessions(Some(&t.0)), 0);
    assert!(dir.exists());
    drop(held);
}

/// Codex review CX-W3: two machines can share a hostname (and a disk); a session from another
/// machine (another machine id) is never swept, even with the same hostname and a dead pid.
#[test]
fn cx_w3_another_machine_with_the_same_hostname_is_never_swept() {
    let t = TempDir::new("twin");
    let other = "machine=ffffffffffffffffffffffffffffffff";
    let dir = session(&t.0, "2222222222222222", Some(&format!("pid={DEAD_PID}\nhost={}\n{other}\napp=wavcraft 0.1.0\n", this_host())));
    assert!(stale_sessions(&t.0).is_empty());
    assert_eq!(sweep_stale_sessions(Some(&t.0)), 0);
    assert!(dir.exists());
}
