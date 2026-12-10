//! S5.6 (#1698): the default session store moves off the OS cache folder (where temp and cache
//! cleaners delete) to the persistent local app data folder. A session a run left in the old
//! cache location must still be found by the start-up recovery scan, not silently lost: the
//! folders recovery scans must still include the old location once the default is the new one.
//! On Windows the old and the new location are the same folder, so these pass there before and
//! after the move; they bite on macOS and Linux, where they are checked.
//!
//! Hook-up, in apps/wavcraft/src/app.rs:
//! `#[cfg(test)] #[path = "s5_6_recovery_roots_tests.rs"] mod s5_6_recovery_roots_tests;`

use std::path::PathBuf;

/// The old default root: `<system cache dir>/wavcraft/sessions` (store.rs, before the move).
fn old_cache_root() -> Option<PathBuf> {
    dirs::cache_dir().map(|d| d.join("wavcraft").join("sessions"))
}

/// The new default root: `<local app data dir>/wavcraft/sessions`, following `machine_id()`.
fn new_data_root() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("wavcraft").join("sessions"))
}

/// Each folder once: a folder listed twice offers the same left-behind session twice.
fn assert_no_repeats(roots: &[PathBuf]) {
    for (i, r) in roots.iter().enumerate() {
        assert!(!roots[i + 1..].contains(r), "{} is scanned twice: {roots:?}", r.display());
    }
}

#[test]
fn a_session_left_in_the_old_cache_location_is_still_found_by_recovery() {
    let (Some(old), Some(new)) = (old_cache_root(), new_data_root()) else { return };
    // What the app scans at start-up (app.rs): the chosen folder and the default. With the default
    // now the data folder, the old cache location must still be among the roots, or the sessions a
    // run left there are never offered for recovery.
    let chosen = std::env::temp_dir().join("wavcraft-s56-chosen-sessions");
    let roots = crate::recovery::roots(&chosen, &new);
    assert_eq!(roots.first(), Some(&chosen), "the chosen folder is scanned first: {roots:?}");
    assert!(roots.contains(&new), "the new default is still scanned: {roots:?}");
    assert!(
        roots.contains(&old),
        "the old cache location {} is not among the recovery roots {roots:?}, so a session left there would be lost",
        old.display()
    );
    assert_no_repeats(&roots);
}

#[test]
fn the_old_cache_location_is_scanned_once_when_it_is_the_chosen_folder() {
    let (Some(old), Some(new)) = (old_cache_root(), new_data_root()) else { return };
    // A user whose chosen session folder is the old cache location (set by hand, or saved in the
    // settings before the move): it is scanned, and only once.
    let roots = crate::recovery::roots(&old, &new);
    assert_eq!(roots.first(), Some(&old), "the chosen folder is scanned first: {roots:?}");
    assert!(roots.contains(&new), "the new default is still scanned: {roots:?}");
    assert_no_repeats(&roots);
    // And with no chosen folder of its own the default is the chosen one: the old location is
    // still scanned, once.
    let roots = crate::recovery::roots(&new, &new);
    assert!(roots.contains(&old), "the old cache location {} is not scanned: {roots:?}", old.display());
    assert_no_repeats(&roots);
}
