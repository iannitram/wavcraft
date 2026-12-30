//! Tests for VST3 bundle scanning, worker execution, name resolution, and stream flushing.

#[cfg(unix)]
mod scan_tests {
    use std::path::Path;
    use std::process::Command;
    use std::time::Duration;

    use super::super::*;

    /// Builds a `sh -c <script>` command for testing worker execution.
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

#[path = "tests/flush.rs"]
mod flush_tests;
