//! CLI logger file appending, rotation, cap, lock, FIFO, and formatting tests.

use std::time::{Duration, Instant, SystemTime};

use log::Log;

use super::super::file::{LOCK_WAIT, Lock, append_options};
use super::super::*;
use super::{logger_in, rec, temp_dir};

#[test]
fn every_run_appends_to_one_file_with_its_process_id() {
    let dir = temp_dir("append");
    for run in 0..2 {
        let l = logger_in(&dir, false);
        rec(&l, log::Level::Warn, "app::x", &format!("run {run}"));
        rec(&l, log::Level::Debug, "other", "third-party debug is filtered");
        l.flush();
    }
    let text = std::fs::read_to_string(dir.join("app-cli.log")).unwrap();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    let pid = std::process::id();
    assert!(lines[0].contains(&format!(" WARN  [{pid} ")) && lines[0].ends_with("app::x: run 0"), "{}", lines[0]);
    assert!(lines[1].ends_with("run 1"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_full_file_moves_aside_at_the_next_run() {
    let dir = temp_dir("rotate");
    std::fs::create_dir_all(&dir).unwrap();
    let full = dir.join("app-cli.log");
    std::fs::File::create(&full).unwrap().set_len(MAX_FILE_BYTES).unwrap();
    let (path, _, len) = open(&dir, "app").unwrap();
    assert_eq!((path, len), (full, 0));
    assert_eq!(std::fs::metadata(dir.join("app-cli.1.log")).unwrap().len(), MAX_FILE_BYTES);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_log_without_room_for_a_run_moves_aside_at_open() {
    let dir = temp_dir("room");
    std::fs::create_dir_all(&dir).unwrap();
    let nearly = dir.join("app-cli.log");
    std::fs::File::create(&nearly).unwrap().set_len(MAX_FILE_BYTES - 1000).unwrap();
    let (path, _, len) = open(&dir, "app").unwrap();
    assert_eq!((path, len), (nearly, 0), "a run with 1000 bytes of room starts a new file");
    assert_eq!(std::fs::metadata(dir.join("app-cli.1.log")).unwrap().len(), MAX_FILE_BYTES - 1000);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_error_line_is_written_past_the_cap() {
    let dir = temp_dir("cap");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("app-cli.log");
    let file = open_append(&path).unwrap();
    // as if the run had already written up to 10 bytes short of the cap
    let l = CliLogger::new(Filter::parse("warn,app=debug"), false, false, Some((path.clone(), file, MAX_FILE_BYTES - 10)));
    rec(&l, log::Level::Warn, "app", "a warning that does not fit");
    rec(&l, log::Level::Info, "app", "neither does this");
    rec(&l, log::Level::Error, "app", "the reason the command failed");
    l.flush();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("the reason the command failed"), "the log: line must point at a file holding the error: {text}");
    assert!(!text.contains("a warning that does not fit") && !text.contains("neither does this"), "{text}");
    assert!(text.contains(&format!("log file reached {MAX_FILE_BYTES} bytes")), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_stale_roll_over_lock_is_taken_over_and_a_live_one_waited_for() {
    let dir = temp_dir("lock");
    std::fs::create_dir_all(&dir).unwrap();
    let lock = dir.join("app-cli.lock");
    // a run died holding it a minute ago
    let f = std::fs::File::create(&lock).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(60)).unwrap();
    drop(f);
    let held = Lock::take(&lock).expect("a stale lock is taken over");
    assert!(lock.is_file());
    // held now: another taker waits LOCK_WAIT, then gives up
    let t0 = Instant::now();
    assert!(Lock::take(&lock).is_none());
    assert!(t0.elapsed() >= LOCK_WAIT);
    drop(held);
    assert!(!lock.exists(), "released");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_run_starts_on_a_new_line_after_a_cut_off_one() {
    let dir = temp_dir("newline");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("app-cli.log"), "a line cut off by a run that died").unwrap();
    let l = logger_in(&dir, false);
    rec(&l, log::Level::Warn, "app", "first");
    rec(&l, log::Level::Warn, "app", "second");
    l.flush();
    let text = std::fs::read_to_string(dir.join("app-cli.log")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text:?}");
    assert_eq!(lines[0], "a line cut off by a run that died");
    assert!(lines[1].ends_with("app: first") && lines[2].ends_with("app: second"), "{text:?}");
    // a file ending in a newline gets none extra
    let l = logger_in(&dir, false);
    rec(&l, log::Level::Warn, "app", "third");
    l.flush();
    assert_eq!(std::fs::read_to_string(dir.join("app-cli.log")).unwrap().lines().count(), 4);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn json_lines_and_collapsed_repeats() {
    let dir = temp_dir("json");
    let l = logger_in(&dir, true);
    for _ in 0..4 {
        rec(&l, log::Level::Warn, "app", "same");
    }
    rec(&l, log::Level::Info, "app", "next");
    l.flush();
    let text = std::fs::read_to_string(dir.join("app-cli.log")).unwrap();
    let msgs: Vec<_> = text.lines().map(|l| l.rsplit_once("\"msg\":").unwrap().1).collect();
    assert_eq!(msgs, ["\"same\"}", "\"previous line repeated 3 times\"}", "\"next\"}"]);
    assert!(text.lines().all(|l| l.starts_with("{\"ts\":\"") && l.contains(&format!("\"pid\":{}", std::process::id()))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_fifo_swapped_in_after_the_check_fails_to_open_instead_of_waiting() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let dir = temp_dir("fifo-race");
    std::fs::create_dir_all(&dir).unwrap();
    let fifo = dir.join("app-cli.log");
    if !std::process::Command::new("mkfifo").arg(&fifo).status().is_ok_and(|s| s.success()) {
        return;
    }
    // the open itself, as if the regular-file check had passed just before the swap
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(append_options(false).open(&fifo).is_err()));
    assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(5)), Ok(true));
    assert!(open(&dir, "app").is_err(), "a FIFO is never the log");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_file_is_not_an_error() {
    let l = CliLogger::new(Filter::parse("info"), false, false, None);
    rec(&l, log::Level::Error, "app", "nowhere to go, and that is fine");
    l.flush();
    assert!(l.path().is_none());
}
