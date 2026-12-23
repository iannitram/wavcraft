//! Whole-process fault tests covering non-Unicode arguments, full stderr, FIFOs, and concurrent
//! log roll-over.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::process::{Command, Stdio};
use std::time::Duration;

use super::{me, temp_dir, wait_at_most};

/// Fault 1: `std::env::args()` panics on an argument that is not Unicode (a Latin-1 file name on
/// Linux), which turned a usage error (exit 2) into a crash (exit 101).
pub(crate) fn a_non_unicode_argument_is_logged_not_a_panic() {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let dir = temp_dir("nonunicode");
        let arg = std::ffi::OsString::from_vec(vec![b'f', 0xff, b'.', b'm', b'o', b'v']);
        let out = me("run", &dir).arg(&arg).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
        let log = std::fs::read_to_string(dir.join("app-cli.log")).unwrap();
        assert!(log.contains("f\u{fffd}.mov"), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Fault 2: `eprintln!` panics when standard error cannot be written, so a failing command with
/// standard error full (`2>/dev/full`) or closed exited 101 instead of 1.
pub(crate) fn a_failing_command_with_standard_error_full_exits_1() {
    let Ok(full) = std::fs::OpenOptions::new().write(true).open("/dev/full") else { return };
    let dir = temp_dir("devfull");
    let status = me("fail", &dir).stdout(Stdio::null()).stderr(full).status().unwrap();
    assert_eq!(status.code(), Some(1), "{status}");
    let log = std::fs::read_to_string(dir.join("app-cli.log")).unwrap();
    assert!(log.contains("the reason it failed"), "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Fault 2, the test helper: a failing test's capture printed its lines with `eprint!` from a
/// destructor running during the panic; a second panic there aborts the whole process.
pub(crate) fn a_failing_test_capture_with_standard_error_full_does_not_abort() {
    let Ok(full) = std::fs::OpenOptions::new().write(true).open("/dev/full") else { return };
    let dir = temp_dir("capture");
    let status = me("capture-panic", &dir).stdout(Stdio::null()).stderr(full).status().unwrap();
    assert_eq!(status.code(), Some(0), "{status}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Fault 3: opening a FIFO for writing waits for a reader, so a FIFO in place of the log file
/// hung every command. The log is never waited for.
pub(crate) fn a_fifo_in_place_of_the_log_does_not_hang() {
    let dir = temp_dir("fifo");
    let fifo = dir.join("app-cli.log");
    match Command::new("mkfifo").arg(&fifo).status() {
        Ok(s) if s.success() => {}
        _ => return, // no mkfifo (Windows): nothing to check
    }
    let mut child = me("run", &dir).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap();
    let status = wait_at_most(&mut child, Duration::from_secs(10));
    assert_eq!(status.and_then(|s| s.code()), Some(0), "the run hung on the FIFO (killed after 10 s) or failed: {status:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Fault 5: 48 runs at once on a full log. The roll-over raced: a 16 MiB earlier file was replaced
/// by a 309-byte one, and lines written into a file that was then moved and replaced were lost.
/// Every run's line must land in the log or the earlier file, and the earlier file must still be
/// the full one.
pub(crate) fn many_runs_at_once_on_a_full_log_lose_nothing() {
    const RUNS: usize = 48;
    for round in 0..5 {
        let dir = temp_dir("concurrent");
        let full = dir.join("app-cli.log");
        let line = format!("{}\n", "x".repeat(99));
        let mut body = String::with_capacity(craft_log::cli::MAX_FILE_BYTES as usize);
        while (body.len() as u64) < craft_log::cli::MAX_FILE_BYTES {
            body.push_str(&line);
        }
        body.push_str("the last line of the full log\n");
        std::fs::write(&full, &body).unwrap();
        let full_len = body.len() as u64;
        let start = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap() + Duration::from_millis(1500);
        let start = start.as_millis().to_string();
        let children: Vec<_> = (0..RUNS)
            .map(|n| {
                me("run", &dir)
                    .env("CRAFT_LOG_TEST_TAG", format!("r{round}-n{n}"))
                    .env("CRAFT_LOG_TEST_START_AT", &start)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap()
            })
            .collect();
        for mut c in children {
            assert_eq!(wait_at_most(&mut c, Duration::from_secs(30)).and_then(|s| s.code()), Some(0));
        }
        let earlier = std::fs::read(dir.join("app-cli.1.log")).unwrap_or_default();
        assert!(earlier.len() as u64 >= full_len, "round {round}: the earlier file was replaced: {} bytes, was {full_len}", earlier.len());
        assert!(String::from_utf8_lossy(&earlier).contains("the last line of the full log"), "round {round}: the full log is gone");
        let both = format!("{}{}", String::from_utf8_lossy(&earlier), std::fs::read_to_string(&full).unwrap_or_default());
        let missing: Vec<usize> = (0..RUNS).filter(|n| !both.contains(&format!("child r{round}-n{n} ran\n"))).collect();
        assert!(missing.is_empty(), "round {round}: no line from runs {missing:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
