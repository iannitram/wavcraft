//! A saved document that is not current still gets its journal written after a failure.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use wavcraft_core::actions::Editor;
use wavcraft_core::autosave::{JOURNAL_FILE, JOURNAL_TMP, Snapshot, write_journal};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, SourceFormat};
use wavcraft_core::store::{Store, StoreOptions};

use super::super::{Recovery, Report};

/// A document with a journal that names `old.wav`, and a folder that stops any further write.
pub(super) fn blocked(name: &str) -> (PathBuf, Editor, PathBuf) {
    let dir = std::env::temp_dir().join(format!("wavcraft-refile-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::create_session(Some(&dir), StoreOptions::default()).unwrap();
    let state = DocState::new(store.clone(), vec![Channel::new()], 8_000, SourceFormat::synthetic(8_000, 1)).unwrap();
    let history = History::new(state, u64::MAX);
    write_journal(&store, &Snapshot::of(&history).with_file(Path::new("old.wav"), None)).unwrap();
    let blocker = store.dir().join(JOURNAL_TMP);
    std::fs::create_dir(&blocker).unwrap();
    (dir, Editor::new(history), blocker)
}

/// Frames until the writer has nothing left, then the frame that sees the outcome.
pub(super) fn frames(r: &mut Recovery, history: &History, ctx: &egui::Context) {
    let started = Instant::now();
    while r.refiles.iter().any(|x| x.saver.stats().pending()) {
        assert!(started.elapsed() < Duration::from_secs(30), "the journal writer is stuck");
        std::thread::sleep(Duration::from_millis(2));
    }
    r.tend_refiles(|_| Some(history), ctx);
}

pub(super) fn journal(history: &History) -> String {
    std::fs::read_to_string(history.current().store().dir().join(JOURNAL_FILE)).unwrap()
}

#[test]
fn a_failed_journal_of_a_parked_document_is_reported_and_retried() {
    let (dir, editor, blocker) = blocked("parked");
    let (mut r, ctx) = (Recovery::new(Vec::new(), None, || ()), egui::Context::default());
    r.refile(&editor.history, Path::new("new.wav"), None);
    frames(&mut r, &editor.history, &ctx);
    assert!(matches!(r.take_report(), Some(Report::Failed(_))));
    assert_eq!(r.take_report(), None);

    std::fs::remove_dir(&blocker).unwrap();
    r.retry_now();
    frames(&mut r, &editor.history, &ctx);
    frames(&mut r, &editor.history, &ctx);
    assert!(journal(&editor.history).contains("new.wav"));
    assert!(matches!(r.take_report(), Some(Report::Cleared(_))));
    assert!(r.refiles.is_empty());
    drop(editor);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_document_made_current_again_takes_over_its_unwritten_journal() {
    let (dir, editor, blocker) = blocked("current");
    let (mut r, ctx) = (Recovery::new(Vec::new(), None, || ()), egui::Context::default());
    r.refile(&editor.history, Path::new("new.wav"), None);
    frames(&mut r, &editor.history, &ctx);
    assert!(matches!(r.take_report(), Some(Report::Failed(_))));
    std::fs::remove_dir(&blocker).unwrap();
    assert_eq!(r.stats().0, 0);

    // It is saved, so nothing else would write its journal.
    let started = Instant::now();
    loop {
        r.track(Some(&editor), Path::new("new.wav"), None, false, &ctx);
        if !r.stats().3 {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(30), "the journal writer is stuck");
        std::thread::sleep(Duration::from_millis(2));
    }
    r.track(Some(&editor), Path::new("new.wav"), None, false, &ctx);
    assert_eq!(r.stats().0, 2, "the same writer goes on: none was joined and started on this thread");
    assert!(journal(&editor.history).contains("new.wav"));
    assert!(matches!(r.take_report(), Some(Report::Cleared(_))));
    assert!(r.refiles.is_empty());
    drop((r, editor));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_recovered_journal_leaves_the_message_of_one_that_still_fails() {
    let (dir_a, a, tmp_a) = blocked("line-a");
    let (dir_b, b, tmp_b) = blocked("line-b");
    // The second fails in its own words, except on Windows, which says "Access is denied" to both:
    // the journal's place is taken, not the temporary's.
    let journal_b = b.history.current().store().dir().join(JOURNAL_FILE);
    std::fs::remove_dir(tmp_b).unwrap();
    std::fs::remove_file(&journal_b).unwrap();
    std::fs::create_dir(&journal_b).unwrap();
    let (mut r, ctx) = (Recovery::new(Vec::new(), None, || ()), egui::Context::default());
    let both = |r: &mut Recovery| {
        let started = Instant::now();
        while r.refiles.iter().any(|x| x.saver.stats().pending()) {
            assert!(started.elapsed() < Duration::from_secs(30), "the journal writer is stuck");
            std::thread::sleep(Duration::from_millis(2));
        }
        let of = |dir: &Path| [&a, &b].into_iter().map(|e| &e.history).find(|h| h.current().store().dir() == dir);
        r.tend_refiles(of, &ctx);
    };
    let mut line = None;
    r.refile(&a.history, Path::new("new.wav"), None);
    both(&mut r);
    r.tell(&mut line);
    let first = line.clone().expect("the first failure is shown");
    r.refile(&b.history, Path::new("new.wav"), None);
    both(&mut r);
    r.tell(&mut line);
    let second = line.clone().expect("the second failure is shown");
    if cfg!(unix) {
        assert_ne!(first, second);
    }

    std::fs::remove_dir(&journal_b).unwrap();
    r.retry_now();
    both(&mut r);
    both(&mut r);
    r.tell(&mut line);
    assert_eq!(line, Some(first), "the first still fails");

    std::fs::remove_dir(&tmp_a).unwrap();
    r.retry_now();
    both(&mut r);
    both(&mut r);
    r.tell(&mut line);
    assert_eq!(line, None);
    drop((r, a, b));
    let _ = (std::fs::remove_dir_all(dir_a), std::fs::remove_dir_all(dir_b));
}
