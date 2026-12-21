//! Atomic owner-only journal writes, background [`Autosaver`] pack pinning, and offer coalescing.

use std::time::Duration;

use wavcraft_core::autosave::{Autosaver, JOURNAL_FILE, JOURNAL_TMP, Snapshot, recover, recoverable_sessions, write_journal};
use wavcraft_core::doc::edit::{self, ChannelMask};
use wavcraft_core::store::{Store, StoreOptions};

use super::{NONE, TempDir, content, edited, opts};

#[test]
fn the_journal_is_atomic_and_owner_only() {
    let t = TempDir::new("atomic");
    let s = Store::create_session(Some(&t.0), opts(1 << 20)).unwrap();
    let mut h = edited(&s, 30_000, 5_000);
    write_journal(&s, &Snapshot::of(&h)).unwrap();
    let first = std::fs::read(s.dir().join(JOURNAL_FILE)).unwrap();
    assert!(!s.dir().join(JOURNAL_TMP).exists(), "the new file is renamed over, none left");
    // A crash while writing the next one leaves its half-written file beside the whole old one.
    std::fs::write(s.dir().join(JOURNAL_TMP), &first[..first.len() / 3]).unwrap();
    let cur = h.current().clone();
    h.push_edit(edit::delete(&cur, 0..10, ChannelMask::ALL, NONE).unwrap());
    drop(cur);
    write_journal(&s, &Snapshot::of(&h)).unwrap();
    let second = std::fs::read(s.dir().join(JOURNAL_FILE)).unwrap();
    assert_ne!(first, second);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(s.dir().join(JOURNAL_FILE)).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "owner-only, mode {mode:o}");
    }
    let n = h.steps().len();
    drop(h);
    drop(s);
    let rec = recover(&recoverable_sessions(&t.0)[0].dir, opts(1 << 20)).unwrap();
    assert_eq!(rec.steps.len(), n);
}

#[test]
fn the_packs_a_durable_journal_names_survive_until_a_newer_journal_is_durable() {
    let t = TempDir::new("pin");
    // Small packs, so dropping the old steps empties and would delete sealed packs.
    let s = Store::create_session(Some(&t.0), StoreOptions { keep: false, ..opts(70_000) }).unwrap();
    let mut h = edited(&s, 150_000, 4_000);
    let saver = Autosaver::start(&s);
    saver.offer(Snapshot::of(&h));
    assert!(saver.wait_idle(Duration::from_secs(20)));
    assert_eq!(saver.stats().written, 1);
    let packs_then = s.packs();
    assert!(packs_then.len() >= 4, "{packs_then:?}");

    // The document shrinks to its first moments, and the history lets every old step go (as the
    // disk cap or Clear History does) before any newer journal exists: the journal on disk
    // still names the old blocks, so their packs must stay.
    let cur = h.current().clone();
    h.push_edit(edit::crop(&cur, 0..4_000, ChannelMask::ALL, NONE).unwrap());
    h.clear();
    drop(cur);
    let now = s.packs();
    assert!(packs_then.iter().all(|p| now.contains(p)), "packs {packs_then:?} -> {now:?}: the autosaver holds the blocks of the journal on disk");
    // The next journal, once durable, lets them go.
    let cur = h.current().clone();
    h.push_edit(edit::delete(&cur, 0..5, ChannelMask::ALL, NONE).unwrap());
    drop(cur);
    saver.offer(Snapshot::of(&h));
    assert!(saver.wait_idle(Duration::from_secs(20)));
    assert_eq!(saver.stats().written, 2);
    let after = s.packs();
    assert!(
        packs_then.iter().any(|p| !after.contains(p)),
        "packs {packs_then:?} -> {after:?}: with the new journal durable the old blocks' packs go"
    );
    let want = content(h.current());
    let dir = s.dir().to_path_buf();
    let n = h.steps().len();
    s.set_keep(true); // the run ends abruptly from here
    drop(saver);
    drop(h);
    drop(s);
    let rec = recover(&dir, opts(70_000)).unwrap();
    assert_eq!(rec.steps.len(), n);
    assert_eq!(content(&rec.steps[rec.cursor].1), want);
}

#[test]
fn offers_pile_up_but_only_the_newest_matters() {
    let t = TempDir::new("coalesce");
    let s = Store::create_session(Some(&t.0), opts(1 << 20)).unwrap();
    let mut h = edited(&s, 30_000, 5_000);
    let saver = Autosaver::start(&s);
    for i in 0..20 {
        let cur = h.current().clone();
        h.push_edit(edit::delete(&cur, 0..(i + 1), ChannelMask::ALL, NONE).unwrap());
        saver.offer(Snapshot::of(&h));
    }
    assert!(saver.wait_idle(Duration::from_secs(20)));
    let st = saver.stats();
    assert_eq!((st.offered, st.handled, st.failed), (20, 20, 0));
    assert!(st.written >= 1 && st.written <= 20);
    let want = content(h.current());
    let (dir, steps) = (s.dir().to_path_buf(), h.steps().len());
    drop(saver);
    drop(h);
    drop(s);
    let rec = recover(&dir, opts(1 << 20)).unwrap();
    assert_eq!(rec.steps.len(), steps, "the journal on disk is the newest snapshot");
    assert_eq!(content(&rec.steps[rec.cursor].1), want);
}
