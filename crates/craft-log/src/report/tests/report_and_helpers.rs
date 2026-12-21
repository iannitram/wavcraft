//! Report rendering, gathered-field, helper probing, FIFO, and newest-file tests.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use super::super::helpers::FFMPEG_TIMEOUT;
use super::super::*;

#[test]
fn a_report_renders_in_order_as_text_and_json_with_unknowns() {
    let mut r = Report::empty();
    r.add("app", "name", "filmcraft");
    r.add("app", "commit", "");
    r.add("graphics", "adapter", "Radeon \"8060S\"");
    r.add("graphics", "adapter", "llvmpipe");
    r.add_logs(Some(Path::new("/tmp/Logs")), &[("newest log", None)], None);
    assert_eq!(r.get("app", "commit"), Some("unknown"));
    assert_eq!(r.get("graphics", "adapter 2"), Some("llvmpipe"));
    assert_eq!(
        r.text(),
        "diagnostic report\n[app]\n  name: filmcraft\n  commit: unknown\n[graphics]\n  adapter: Radeon \"8060S\"\n  adapter 2: llvmpipe\n[logs]\n  folder: /tmp/Logs\n  newest log: none\n  newest crash file: none\n"
    );
    assert_eq!(
        r.json(),
        r#"{"app":{"name":"filmcraft","commit":"unknown"},"graphics":{"adapter":"Radeon \"8060S\"","adapter 2":"llvmpipe"},"logs":{"folder":"/tmp/Logs","newest log":"none","newest crash file":"none"}}"#
    );
    assert_eq!(Report::empty().json(), "{}");
}

#[test]
fn the_gathered_fields_are_never_missing() {
    let app = App { name: "testapp", version: "1.0.0", ours: "testapp", default_filter: "info" };
    let mut r = Report::new(&app);
    r.add_switches(&["TESTAPP_"], &[]);
    r.add_helpers();
    for (s, k) in [("app", "commit"), ("system", "kernel"), ("system", "session"), ("processor", "threads"), ("memory", "total"), ("helpers", "ffmpeg")] {
        assert!(r.get(s, k).is_some_and(|v| !v.is_empty()), "{s}/{k} in {}", r.text());
    }
    if cfg!(target_os = "linux") {
        assert_ne!(r.get("system", "kernel"), Some(UNKNOWN));
        assert_ne!(r.get("memory", "total"), Some(UNKNOWN));
    }
}

#[test]
fn a_program_that_does_not_answer_is_given_up_on() {
    if !cfg!(unix) || !Path::new("/bin/sleep").is_file() {
        return;
    }
    let t0 = Instant::now();
    let got = first_line_of(Path::new("/bin/sleep"), &["5"], Duration::from_millis(200));
    assert!(got.is_err_and(|e| e.contains("no answer")));
    assert!(t0.elapsed() < Duration::from_secs(3));
    assert_eq!(first_line_of(Path::new("/bin/echo"), &["hello"], FFMPEG_TIMEOUT).as_deref(), Ok("hello"));
}

#[cfg(unix)]
#[test]
fn a_background_child_holding_stdout_still_returns_its_line() {
    if !Path::new("/bin/sh").is_file() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("craft-log-report-bg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("wrapper.sh");
    std::fs::write(&script, "#!/bin/sh\nsleep 30 &\necho hi\n").unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let t0 = Instant::now();
    // run it through sh rather than exec: another test's fork can briefly hold the just-written file open (ETXTBSY)
    let got = first_line_of(Path::new("/bin/sh"), &[script.to_str().unwrap()], Duration::from_millis(300));
    assert_eq!(got.as_deref(), Ok("hi"));
    assert!(t0.elapsed() < Duration::from_secs(2), "call took {:?}", t0.elapsed());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_no_newline_line_is_returned_after_a_background_child_holds_stdout_open() {
    if !Path::new("/bin/sh").is_file() {
        return;
    }
    let timeout = Duration::from_millis(300);
    let t0 = Instant::now();
    let got = first_line_of(Path::new("/bin/sh"), &["-c", "printf hi; sleep 30 &"], timeout);
    assert_eq!(got.as_deref(), Ok("hi"));
    assert!(t0.elapsed() < timeout + Duration::from_secs(1), "call took {:?}", t0.elapsed());
}

#[test]
fn a_fifo_in_place_of_a_log_is_not_waited_for() {
    let dir = std::env::temp_dir().join(format!("craft-log-report-fifo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let fifo = dir.join("app.log");
    if !Command::new("mkfifo").arg(&fifo).status().is_ok_and(|s| s.success()) {
        return; // no mkfifo (Windows): nothing to check
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(last_line_with(&fifo, "x", 10)));
    let got = rx.recv_timeout(Duration::from_secs(5));
    assert_eq!(got, Ok(None), "reading the previous run's end waited on a FIFO");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_helpers_are_probed_without_waiting() {
    if !cfg!(unix) {
        return;
    }
    let dir = std::env::temp_dir().join(format!("craft-log-report-helpers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // an ffmpeg that takes a second to answer, as a cold disk or a virus scanner makes it
    let slow = dir.join("ffmpeg");
    std::fs::write(&slow, "#!/bin/sh\nsleep 1\necho \"ffmpeg version 9.9-test\"\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&slow, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let t0 = Instant::now();
    let probe = probe_in_background("report-test", move || ffmpeg_helper(Some(slow))).unwrap();
    assert!(t0.elapsed() < Duration::from_millis(300), "the caller waited {:?}", t0.elapsed());
    let value = probe.join().unwrap();
    assert!(value.ends_with("(ffmpeg version 9.9-test)"), "{value}");
    assert!(t0.elapsed() >= Duration::from_secs(1));
    let mut r = Report::empty();
    r.add_helpers_later();
    assert!(r.get("helpers", "ffmpeg").is_some_and(|v| v.contains("background")));
    assert_eq!(ffmpeg_helper(None), "not found on PATH");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_newest_file_is_found_by_name() {
    let dir = std::env::temp_dir().join(format!("craft-log-report-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("crash-1.log"), "x").unwrap();
    std::fs::write(dir.join("app.log"), "x").unwrap();
    assert_eq!(newest_file(&dir, &|n| n.starts_with("crash-")), Some(dir.join("crash-1.log")));
    assert_eq!(newest_file(&dir, &|n| n.ends_with(".txt")), None);
    assert!(modified(&dir.join("app.log")).is_some());
    std::fs::write(dir.join("run.log"), "start\nrun ended: one\nmiddle\nrun ended: two\nlast\n").unwrap();
    assert_eq!(last_line_with(&dir.join("run.log"), "run ended:", 4096).as_deref(), Some("run ended: two"));
    assert_eq!(last_line_with(&dir.join("run.log"), "run ended:", 5), None, "only the tail is read");
    assert_eq!(last_line_with(&dir.join("missing.log"), "x", 10), None);
    let _ = std::fs::remove_dir_all(&dir);
}
