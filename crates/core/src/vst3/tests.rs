#[cfg(unix)]
mod scan_tests {
    use std::path::Path;
    use std::process::Command;
    use std::time::Duration;

    use super::super::*;

    fn sh(script: &str) -> Command {
        let mut c = Command::new("sh");
        c.arg("-c").arg(script);
        c
    }

    #[test]
    fn an_empty_or_missing_folder_has_no_bundles() {
        let dir = std::env::temp_dir().join(format!("wavcraft-vst3-empty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(find_bundles(&[dir.clone(), dir.join("nope")]).is_empty());
        let r = scan_with(Path::new("/nonexistent/worker"), std::slice::from_ref(&dir), Duration::from_secs(1));
        assert_eq!(r, ScanReport::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn worker_output_is_parsed_and_noise_ignored() {
        let text = format!("plugin says hello\n{WORKER_TAG}\tvst3:ABCD\tVerb\tAcme\t/x/Verb.vst3\n{WORKER_TAG}\tbad\n\n");
        let found = parse_worker_output(&text);
        assert_eq!(found, vec![Found { id: "vst3:ABCD".into(), name: "Verb".into(), vendor: "Acme".into(), path: "/x/Verb.vst3".into() }]);
    }

    #[test]
    fn a_worker_that_hangs_is_killed_at_the_timeout() {
        let t = std::time::Instant::now();
        let r = run_worker(sh("sleep 30"), Duration::from_millis(300));
        assert!(r.unwrap_err().contains("did not answer"));
        assert!(t.elapsed() < Duration::from_secs(10), "took {:?}", t.elapsed());
    }

    #[test]
    fn a_worker_that_crashes_is_an_error_and_one_that_answers_is_read() {
        assert!(run_worker(sh("kill -SEGV $$"), Duration::from_secs(5)).unwrap_err().contains("crashed"));
        let line = format!("printf '{WORKER_TAG}\\tvst3:AA\\tGain\\tV\\t/p\\n'");
        let ok = run_worker(sh(&line), Duration::from_secs(5)).unwrap();
        assert_eq!(ok.len(), 1);
        assert_eq!(ok[0].name, "Gain");
    }

    #[test]
    fn resolve_by_name_or_id_and_unknown_names_say_so() {
        set_found(vec![Found { id: "vst3:00FF".into(), name: "Fixture Gain".into(), vendor: String::new(), path: "/p".into() }]);
        assert_eq!(resolve("vst3:fixture gain").unwrap().id, "vst3:00FF");
        assert_eq!(resolve("vst3:00ff").unwrap().name, "Fixture Gain");
        assert!(resolve("vst3:Nope").unwrap_err().contains("VST3 list"));
        set_found(Vec::new());
        assert!(resolve("vst3:Nope").unwrap_err().contains("VST3 scan"));
    }
}

mod flush_tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::ThreadId;
    use std::time::{Duration, Instant};

    use crate::effects::EffectStream;

    use super::super::flush::Hosted;
    use super::super::stream::Vst3Stream;
    use super::super::take_flush_errors;

    /// Adds 1 to every sample; `reactivate` records its thread, takes `delay`, and fails if asked.
    struct Mock {
        reactivations: Arc<AtomicUsize>,
        thread: Arc<Mutex<Option<ThreadId>>>,
        fail: Arc<AtomicBool>,
        delay: Duration,
    }

    impl Hosted for Mock {
        fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
            for ch in io {
                for x in ch.iter_mut().take(frames) {
                    *x += 1.0;
                }
            }
        }

        fn reactivate(&mut self) -> Result<(), String> {
            *self.thread.lock().unwrap() = Some(std::thread::current().id());
            std::thread::sleep(self.delay);
            self.reactivations.fetch_add(1, Ordering::SeqCst);
            if self.fail.load(Ordering::SeqCst) { Err("refused".into()) } else { Ok(()) }
        }
    }

    struct Rig {
        stream: Vst3Stream,
        reactivations: Arc<AtomicUsize>,
        thread: Arc<Mutex<Option<ThreadId>>>,
        fail: Arc<AtomicBool>,
    }

    fn rig(name: &str, delay: Duration) -> Rig {
        let (reactivations, thread, fail) = (Arc::new(AtomicUsize::new(0)), Arc::new(Mutex::new(None)), Arc::new(AtomicBool::new(false)));
        let mock = Mock { reactivations: reactivations.clone(), thread: thread.clone(), fail: fail.clone(), delay };
        let stream = Vst3Stream::new(Box::new(mock), name.into(), 1, Duration::from_millis(1)).unwrap();
        Rig { stream, reactivations, thread, fail }
    }

    fn run(stream: &mut Vst3Stream) -> f32 {
        let input = [0.0f32; 4];
        let mut out = [9.0f32; 4];
        stream.process_block(&[&input], &mut [&mut out]);
        out[0]
    }

    fn wait_until(what: &str, mut cond: impl FnMut() -> bool) {
        let t = Instant::now();
        while !cond() {
            assert!(t.elapsed() < Duration::from_secs(10), "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_reset_reactivates_the_plugin_on_the_flush_thread_not_the_caller() {
        let mut r = rig("flush-thread", Duration::ZERO);
        assert_eq!(run(&mut r.stream), 1.0, "the plugin processes before any reset");
        r.stream.reset();
        wait_until("the reactivation", || r.reactivations.load(Ordering::SeqCst) == 1);
        let flusher = r.thread.lock().unwrap().expect("reactivate ran");
        assert_ne!(flusher, std::thread::current().id(), "reactivate must not run on the calling (audio) thread");
        wait_until("the bypass to lift", || !r.stream.link.flush.load(Ordering::SeqCst));
        assert_eq!(run(&mut r.stream), 1.0, "the plugin processes again after the flush");
    }

    #[test]
    fn reset_returns_at_once_and_the_plugin_is_bypassed_while_it_flushes() {
        let mut r = rig("slow-flush", Duration::from_millis(400));
        run(&mut r.stream);
        let t = Instant::now();
        r.stream.reset();
        assert!(t.elapsed() < Duration::from_millis(200), "reset waited for the flush: {:?}", t.elapsed());
        let t = Instant::now();
        assert_eq!(run(&mut r.stream), 0.0, "the input passes through unprocessed while the flush runs");
        assert!(t.elapsed() < Duration::from_millis(200), "the block waited for the flush: {:?}", t.elapsed());
        wait_until("the flush", || r.reactivations.load(Ordering::SeqCst) == 1);
        wait_until("the plugin back in the path", || run(&mut r.stream) == 1.0);
    }

    #[test]
    fn a_failed_reactivation_is_reported_and_keeps_the_plugin_bypassed_until_one_works() {
        let mut r = rig("refuser", Duration::ZERO);
        run(&mut r.stream);
        r.fail.store(true, Ordering::SeqCst);
        r.stream.reset();
        wait_until("the failed flush", || r.reactivations.load(Ordering::SeqCst) == 1 && !r.stream.link.flush.load(Ordering::SeqCst));
        let errors: Vec<String> = take_flush_errors().into_iter().filter(|e| e.starts_with("refuser:")).collect();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("refused"), "{errors:?}");
        assert_eq!(run(&mut r.stream), 0.0, "a plugin that could not be flushed stays out of the path");
        r.fail.store(false, Ordering::SeqCst);
        r.stream.reset();
        wait_until("the second flush", || r.reactivations.load(Ordering::SeqCst) == 2 && !r.stream.link.flush.load(Ordering::SeqCst));
        assert_eq!(run(&mut r.stream), 1.0, "a later good flush puts it back");
    }

    #[test]
    fn a_reset_of_a_plugin_that_processed_nothing_asks_for_no_flush() {
        let mut r = rig("untouched", Duration::ZERO);
        r.stream.reset();
        assert!(!r.stream.link.flush.load(Ordering::SeqCst), "a fresh plugin is not bypassed");
        assert_eq!(run(&mut r.stream), 1.0, "it processes from the first block");
        r.stream.reset();
        wait_until("the flush", || r.reactivations.load(Ordering::SeqCst) == 1 && !r.stream.link.flush.load(Ordering::SeqCst));
        r.stream.reset();
        assert!(!r.stream.link.flush.load(Ordering::SeqCst), "a second reset with no audio in between asks for nothing");
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(r.reactivations.load(Ordering::SeqCst), 1, "only the reset after audio flushed");
        assert_eq!(run(&mut r.stream), 1.0);
    }

    #[test]
    fn the_flush_thread_ends_when_the_stream_is_dropped() {
        let r = rig("dropper", Duration::ZERO);
        let link = Arc::clone(&r.stream.link);
        drop(r);
        wait_until("the flush thread to let go", || Arc::strong_count(&link) == 1);
    }
}
