//! Leaving a document loses nothing of its journal, and no message outlives its retries.

use std::path::Path;
use std::time::{Duration, Instant};

use wavcraft_core::actions::Editor;

use super::super::{Recovery, Report};
use super::tests::{blocked, frames, journal};

/// Frames of the current document until its write is over and seen.
fn current(r: &mut Recovery, editor: &Editor, ctx: &egui::Context) {
    let started = Instant::now();
    r.track(Some(editor), Path::new("new.wav"), None, true, ctx);
    while r.stats().3 {
        assert!(started.elapsed() < Duration::from_secs(30), "the journal writer is stuck");
        std::thread::sleep(Duration::from_millis(2));
    }
    r.track(Some(editor), Path::new("new.wav"), None, true, ctx);
}

/// A step that changes no audio, named so that the journal shows it.
fn edit(editor: &mut Editor) {
    let state = (**editor.history.current()).clone();
    editor.history.push_metadata("later-edit", state);
}

fn setup() -> (Recovery, egui::Context) {
    (Recovery::new(Vec::new(), None, || ()), egui::Context::default())
}

#[test]
fn an_unsaved_document_left_while_failing_is_retried_while_parked() {
    let (dir_a, mut a, blocker) = blocked("left-a");
    let (dir_b, b, other) = blocked("left-b");
    std::fs::remove_dir(other).unwrap();
    let (mut r, ctx) = setup();
    edit(&mut a);
    current(&mut r, &a, &ctx);
    assert!(matches!(r.take_report(), Some(Report::Failed(_))));

    current(&mut r, &b, &ctx);
    frames(&mut r, &a.history, &ctx);
    std::fs::remove_dir(&blocker).unwrap();
    r.retry_now();
    frames(&mut r, &a.history, &ctx);
    frames(&mut r, &a.history, &ctx);
    assert!(journal(&a.history).contains("later-edit"));
    assert!(matches!(r.take_report(), Some(Report::Cleared(_))));
    assert!(r.refiles.is_empty());
    drop((r, a, b));
    let _ = (std::fs::remove_dir_all(dir_a), std::fs::remove_dir_all(dir_b));
}

#[test]
fn an_edit_not_yet_handed_over_is_written_when_the_document_is_left() {
    let (dir, mut a, blocker) = blocked("unoffered");
    std::fs::remove_dir(blocker).unwrap();
    let (mut r, ctx) = setup();
    r.configure(true, 3600);
    current(&mut r, &a, &ctx);
    edit(&mut a);
    current(&mut r, &a, &ctx);
    assert!(!journal(&a.history).contains("later-edit"), "held back by the interval");
    r.stop();
    frames(&mut r, &a.history, &ctx);
    frames(&mut r, &a.history, &ctx);
    assert!(journal(&a.history).contains("later-edit"));
    assert!(r.refiles.is_empty());
    drop((r, a));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn closing_a_failing_document_takes_the_message_down() {
    let (dir, a, _blocker) = blocked("closed");
    let (mut r, ctx) = setup();
    current(&mut r, &a, &ctx);
    let Some(Report::Failed(message)) = r.take_report() else { panic!("no failure") };
    r.close(a.history.current().store().dir());
    assert_eq!(r.take_report(), Some(Report::Cleared(message)));
    assert!(r.refiles.is_empty());
    drop((r, a));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn auto_save_off_takes_the_message_down_and_on_again_retries_the_parked() {
    let (dir, a, blocker) = blocked("off");
    let (mut r, ctx) = setup();
    r.refile(&a.history, Path::new("new.wav"), None);
    frames(&mut r, &a.history, &ctx);
    let Some(Report::Failed(message)) = r.take_report() else { panic!("no failure") };
    r.configure(false, 1);
    frames(&mut r, &a.history, &ctx);
    assert_eq!((r.take_report(), r.take_report()), (Some(Report::Cleared(message)), None));
    std::fs::remove_dir(&blocker).unwrap();
    r.configure(true, 1);
    r.retry_now();
    frames(&mut r, &a.history, &ctx);
    frames(&mut r, &a.history, &ctx);
    assert!(journal(&a.history).contains("new.wav"));
    assert!(r.refiles.is_empty());
    drop((r, a));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_message_two_journals_share_stays_while_one_still_fails() {
    let (dir_a, a, _keep) = blocked("both-a");
    let (dir_b, b, _also) = blocked("both-b");
    let (mut r, ctx) = setup();
    current(&mut r, &a, &ctx);
    let Some(Report::Failed(message)) = r.take_report() else { panic!("no failure") };
    current(&mut r, &b, &ctx);
    assert_eq!(r.take_report(), Some(Report::Failed(message)), "the same words for the other");
    // A is closed; B still fails.
    r.tend_refiles(|_| None, &ctx);
    assert_eq!(r.take_report(), None);
    drop((r, a, b));
    let _ = (std::fs::remove_dir_all(dir_a), std::fs::remove_dir_all(dir_b));
}

#[test]
fn closing_one_document_keeps_the_writer_of_another() {
    let (dir_a, mut a, blocker) = blocked("keeps-a");
    let (dir_b, b, other) = blocked("keeps-b");
    std::fs::remove_dir(blocker).unwrap();
    std::fs::remove_dir(other).unwrap();
    let (mut r, ctx) = setup();
    r.configure(true, 3600);
    current(&mut r, &a, &ctx);
    edit(&mut a);
    current(&mut r, &a, &ctx);
    // B is switched to and closed before the next frame.
    r.close(b.history.current().store().dir());
    current(&mut r, &b, &ctx);
    frames(&mut r, &a.history, &ctx);
    frames(&mut r, &a.history, &ctx);
    assert!(journal(&a.history).contains("later-edit"));
    drop((r, a, b));
    let _ = (std::fs::remove_dir_all(dir_a), std::fs::remove_dir_all(dir_b));
}
