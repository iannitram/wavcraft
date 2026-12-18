use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use log::Log;

use super::file::{LOCK_WAIT, Lock, append_options};
use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("craft-log-cli-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn logger_in(dir: &Path, json: bool) -> CliLogger {
    CliLogger::new(Filter::parse("warn,app=debug"), json, false, open(dir, "app").ok())
}

fn rec(l: &CliLogger, level: log::Level, target: &str, msg: &str) {
    l.log(&log::Record::builder().level(level).target(target).args(format_args!("{msg}")).build());
}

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
fn secret_arguments_show_as_stars_wherever_they_appear() {
    let args: Vec<String> =
        ["prog", "--token", "s3cr3t", "--token=0th3r", "--name", "s3cr3t-ish", "--token"].iter().map(|s| (*s).to_owned()).collect();
    let (shown, secrets) = mask_args(&args, &["--token"]);
    assert_eq!(shown.join(" "), "prog --token *** --token=*** --name s3cr3t-ish --token");
    assert_eq!(secrets, ["s3cr3t", "0th3r"]);
    assert_eq!(mask_args(&args, &[]).0, args, "nothing is secret unless named");
    let dir = temp_dir("secret");
    let l = CliLogger::new(Filter::parse("info"), true, false, open(&dir, "app").ok()).with_secrets(secrets);
    rec(&l, log::Level::Error, "app", "login failed for s3cr3t (0th3r)");
    l.flush();
    let text = std::fs::read_to_string(dir.join("app-cli.log")).unwrap();
    assert!(text.contains("\"msg\":\"login failed for *** (***)\"") && !text.contains("s3cr3t") && !text.contains("0th3r"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_non_unicode_argument_is_shown_lossily() {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let arg = std::ffi::OsString::from_vec(vec![b'a', 0xff, b'b']);
        let args = vec!["prog".to_owned(), arg.to_string_lossy().into_owned()];
        assert_eq!(mask_args(&args, &["--token"]).0.join(" "), "prog a\u{fffd}b");
    }
}

#[test]
fn url_passwords_env_secrets_and_the_apps_own_test_are_hidden() {
    let args: Vec<String> = [
        "prog",
        "import",
        "https://sam:hunter22pw@example.com/a.mp4",
        "https://ghp_tokenuser1@example.com/b",
        "tok-envsecret-123",
        "--key=0123abcd",
        "0123abcd",
        "https://example.com/plain",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    let hex = |a: &str| a.len() == 8 && a.bytes().all(|b| b.is_ascii_hexdigit());
    let (shown, secrets) = mask_args_checked(&args, &[], &hex, &["tok-envsecret-123".to_owned()]);
    assert_eq!(shown[5..], ["--key=***", "***", "https://example.com/plain"]);
    for s in ["hunter22pw", "ghp_tokenuser1", "tok-envsecret-123", "0123abcd"] {
        assert!(secrets.iter().any(|x| x == s), "{s} in {secrets:?}");
    }
    let dir = temp_dir("url-env");
    let l = CliLogger::new(Filter::parse("info"), false, false, open(&dir, "app").ok()).with_secrets(secrets);
    rec(&l, log::Level::Info, "app", &format!("command line: {}", shown.join(" ")));
    rec(&l, log::Level::Error, "app", "import: https://sam:hunter22pw@example.com/a.mp4 and tok-envsecret-123: not found");
    l.flush();
    let text = std::fs::read_to_string(dir.join("app-cli.log")).unwrap();
    assert!(["hunter22pw", "ghp_tokenuser1", "tok-envsecret-123", "0123abcd"].iter().all(|s| !text.contains(s)), "{text}");
    assert!(text.contains("https://sam:***@example.com/a.mp4") && text.contains("https://***@example.com/b"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_long_non_path_values_of_secret_switches_are_hidden() {
    // an absolute path as this system writes one (Windows: a drive letter)
    let sock = if cfg!(windows) { r"C:\Users\sam\ssh-agent" } else { "/run/user/1000/ssh" };
    let vars: Vec<(String, String)> =
        [("APP_TOKEN", "tok-envsecret-123"), ("SSH_AUTH_SOCK", sock), ("APP_PASS", "short"), ("APP_DATA_DIR", "not-a-secret-at-all")]
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect();
    assert_eq!(env_secret_values(&vars), ["tok-envsecret-123"]);
}

#[test]
fn a_secret_flag_where_its_value_should_be_does_not_hide_the_next_secret() {
    let args: Vec<String> = ["prog", "--token", "--token", "s3cr3t", "--token", "--token=0th3r"].iter().map(|s| (*s).to_owned()).collect();
    let (shown, secrets) = mask_args(&args, &["--token"]);
    assert_eq!(shown.join(" "), "prog --token --token *** --token --token=***");
    assert_eq!(secrets, ["s3cr3t", "0th3r"]);
    // the app's own test sees every argument, two tokens side by side included
    let (a, b) = ("a".repeat(64), "b".repeat(64));
    let args: Vec<String> = ["prog", "serve", "--token", &a, &b].iter().map(|s| (*s).to_owned()).collect();
    let hex64 = |v: &str| v.len() == 64 && v.bytes().all(|c| c.is_ascii_hexdigit());
    let (shown, secrets) = mask_args_checked(&args, &["--token"], &hex64, &[]);
    assert_eq!(shown.join(" "), "prog serve --token *** ***");
    assert_eq!(secrets, [a, b]);
}

#[test]
fn no_file_is_not_an_error() {
    let l = CliLogger::new(Filter::parse("info"), false, false, None);
    rec(&l, log::Level::Error, "app", "nowhere to go, and that is fine");
    l.flush();
    assert!(l.path().is_none());
}
