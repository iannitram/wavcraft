//! The question names each kind of running work.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::mpsc::channel;

use super::super::ux_probe_tests::Scratch;
use super::super::*;
use super::tests::saved;

#[test]
fn each_kind_of_work_is_named() {
    let scratch = Scratch::new("quit-names");
    let mut app = saved(&scratch);
    let ctx = app.ctx.clone();
    app.run_action(ActionId::EpisodeCheck, &ctx).expect("a check");
    app.start_append(false, vec![scratch.0.join("tone.wav")], &ctx).expect("an append");
    app.insert_file(scratch.0.join("tone.wav"), &ctx).expect("an insert");
    let state = app.editor.as_ref().map(|e| e.history.current().clone()).expect("a document");
    app.matcher.start_run(state);
    let names = app.quit_work().droppable;
    for key in ["work.episode_check", "work.open_append", "work.insert_audio", "work.match_loudness"] {
        assert!(names.contains(&tr(key)), "{key}: {names:?}");
    }
    app.drop_work();
    assert!(!app.quit_has_work());
}

#[test]
fn work_started_from_a_menu_is_named_too() {
    let scratch = Scratch::new("quit-names-more");
    let mut app = saved(&scratch);
    let base = app.editor.as_ref().map(|e| e.history.current().clone()).expect("a document");
    let progress = Arc::new(AtomicU32::new(0));
    app.making = Some(Making { what: "Copy to New", result: channel().1, progress: progress.clone() });
    app.batch_write = Some(BatchWrite { what: "Export", result: channel().1, progress });
    app.save_all = Some(SaveAllRun { queue: Vec::new(), interactive: false, back_to: app.doc_id, skipped: 0 });
    let plan = RecPlan { mode: RecMode::Insert, target: Default::default(), cursor: 0, selection: 0..0 };
    app.integrating = Some(Integrating { result: channel().1, base, doc_id: app.doc_id, path: scratch.0.join("take.wav"), plan });
    let work = app.quit_work();
    assert_eq!(work.droppable, [tr("work.take"), "Copy to New".to_string()]);
    assert_eq!(work.writing, [tr("work.save_all"), "Export".to_string()]);
}

#[test]
fn a_mixdown_a_timed_recording_and_a_batch_are_named() {
    let scratch = Scratch::new("quit-names-rest");
    let mut app = saved(&scratch);
    let ctx = app.ctx.clone();
    let (progress, cancel) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
    let path = PathBuf::from("Mixdown");
    app.opening = Some(Opening { path, result: channel().1, cancel, progress, fresh: true, started: Instant::now() });
    let fmt = app.rec.start_format(Some(2));
    app.rec.arm(fmt, std::time::Duration::from_secs(3600), None).expect("armed");
    let out = scratch.0.join("out");
    std::fs::create_dir_all(&out).expect("a folder");
    for line in [format!("add {}", scratch.0.join("tone.wav").display()), format!("out {}", out.display()), "run".to_string()] {
        let answer = app.batch.control(&line, &app.sessions.path.clone(), &ctx);
        assert!(answer.starts_with("OK"), "{answer}");
    }
    let work = app.quit_work();
    assert_eq!(work.droppable, [tr("work.mixdown"), tr("work.timed_record")]);
    assert_eq!(work.writing, [tr("work.batch")]);
}
