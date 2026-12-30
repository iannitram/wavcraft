//! Tests for background job execution, progress, cancellation, errors, and wakeups.

use super::*;

#[test]
fn a_job_runs_off_the_calling_thread_reports_progress_and_hands_back_the_edit() {
    let t = TempDir::new("run");
    let frames = BLOCK_FRAMES * 6 + 100;
    let doc = Arc::new(doc_from(&t.0, &wave(frames, 0.5)));
    let caller = std::thread::current().id();
    let mut slow = copy_slowly(20);
    let mut job = Job::spawn_replace(doc.clone(), 0..frames as u64, ChannelMask::ALL, "Slow", Crossfades::NONE, None, move |at, i, o| {
        assert_ne!(std::thread::current().id(), caller, "the producer runs on the worker");
        slow(at, i, o)
    });
    assert!(Arc::ptr_eq(job.base(), &doc), "the job remembers the state it started from");
    assert_eq!(job.label(), "Slow");
    let mut last = 0.0;
    let mut mid = false;
    let edit = loop {
        let p = job.progress();
        assert!(p >= last && (0.0..=1.0).contains(&p), "progress {p} after {last}");
        last = p;
        mid |= p > 0.0 && p < 1.0;
        match job.poll() {
            JobPoll::Done(r) => break r.unwrap(),
            JobPoll::Running => std::thread::sleep(Duration::from_millis(2)),
        }
    };
    assert!(mid, "progress was seen between 0 and 100 %");
    assert_eq!(job.progress(), 1.0);
    assert_eq!(content(&edit.state), content(&doc), "an identity producer leaves the audio as it was");
    // The window's thread pushes the undo step.
    let mut h = History::new((*doc).clone(), 1 << 30);
    h.push_edit(edit);
    assert_eq!(h.steps().len(), 2);
    assert_eq!(h.undo_label(), Some("Slow"));
}

#[test]
fn cancel_stops_the_job_and_leaves_the_document_alone() {
    let t = TempDir::new("cancel");
    let frames = BLOCK_FRAMES * 50;
    let doc = Arc::new(doc_from(&t.0, &wave(frames, 0.5)));
    let before = content(&doc);
    let mut job = Job::spawn_replace(doc.clone(), 0..frames as u64, ChannelMask::ALL, "Slow", Crossfades::NONE, None, copy_slowly(30));
    while job.progress() == 0.0 {
        std::thread::sleep(Duration::from_millis(2));
    }
    job.cancel();
    assert!(job.is_cancelled());
    assert!(matches!(wait(&mut job), Err(EditError::Cancelled)));
    assert!(job.progress() < 1.0);
    assert_eq!(content(&doc), before);
}

#[test]
fn a_producer_error_comes_back_as_the_result() {
    let t = TempDir::new("error");
    let doc = Arc::new(doc_from(&t.0, &wave(BLOCK_FRAMES * 2, 0.5)));
    let mut job = Job::spawn_replace(doc, 0..(BLOCK_FRAMES * 2) as u64, ChannelMask::ALL, "Bad", Crossfades::NONE, None, |_, _, _| {
        Err(io::Error::other("test: the effect failed"))
    });
    assert!(matches!(wait(&mut job), Err(EditError::Io(_))));
}

#[test]
fn a_panicking_producer_is_an_error_not_a_hang() {
    let t = TempDir::new("panic");
    let doc = Arc::new(doc_from(&t.0, &wave(BLOCK_FRAMES, 0.5)));
    let mut job = Job::spawn_replace(doc, 0..BLOCK_FRAMES as u64, ChannelMask::ALL, "Boom", Crossfades::NONE, None, |_, _, _| panic!("test panic"));
    assert!(matches!(wait(&mut job), Err(EditError::Io(_))));
}

#[test]
fn the_wake_callback_runs_when_the_job_ends() {
    let t = TempDir::new("wake");
    let doc = Arc::new(doc_from(&t.0, &wave(BLOCK_FRAMES, 0.5)));
    let woke = Arc::new(AtomicU32::new(0));
    let w = woke.clone();
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        w.fetch_add(1, Ordering::Relaxed);
    });
    let mut job = Job::spawn_replace(doc, 0..BLOCK_FRAMES as u64, ChannelMask::ALL, "Gain", Crossfades::NONE, Some(wake), gain(0.0));
    wait(&mut job).unwrap();
    // The worker wakes after sending; give it a moment.
    let t0 = Instant::now();
    while woke.load(Ordering::Relaxed) == 0 && t0.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(woke.load(Ordering::Relaxed) >= 1);
}
