//! Whole-process checks of the command-line logger: things a unit test cannot reach because they
//! live in the process itself (its arguments, its standard error, a hang at open). This file has
//! its own `main` (`harness = false`): run as a test it starts copies of itself as the "program"
//! (`CRAFT_LOG_TEST_CHILD=<role>`), each with what the case needs, and checks how they end.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "process/cases.rs"]
mod cases;
#[path = "process/secrets.rs"]
mod secrets;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const APP: craft_log::App = craft_log::App { name: "app", version: "1.0.0", ours: "app", default_filter: "warn,app=info" };

/// Dispatches either a spawned child role or the full suite of whole-process test cases.
fn main() {
    if let Ok(role) = std::env::var("CRAFT_LOG_TEST_CHILD") {
        child(&role);
        return;
    }
    let cases: &[(&str, fn())] = &[
        ("a_non_unicode_argument_is_logged_not_a_panic", cases::a_non_unicode_argument_is_logged_not_a_panic),
        ("a_failing_command_with_standard_error_full_exits_1", cases::a_failing_command_with_standard_error_full_exits_1),
        ("a_failing_test_capture_with_standard_error_full_does_not_abort", cases::a_failing_test_capture_with_standard_error_full_does_not_abort),
        ("a_fifo_in_place_of_the_log_does_not_hang", cases::a_fifo_in_place_of_the_log_does_not_hang),
        ("many_runs_at_once_on_a_full_log_lose_nothing", cases::many_runs_at_once_on_a_full_log_lose_nothing),
        ("a_secret_argument_is_never_logged", secrets::a_secret_argument_is_never_logged),
        ("a_url_password_or_a_secret_switchs_value_is_never_logged", secrets::a_url_password_or_a_secret_switchs_value_is_never_logged),
    ];
    let filter = std::env::args().skip(1).find(|a| !a.starts_with('-'));
    let mut failed = Vec::new();
    for (name, case) in cases {
        if filter.as_deref().is_some_and(|f| !name.contains(f)) {
            continue;
        }
        let ok = std::panic::catch_unwind(case).is_ok();
        println!("test {name} ... {}", if ok { "ok" } else { "FAILED" });
        if !ok {
            failed.push(*name);
        }
    }
    if !failed.is_empty() {
        println!("failures: {failed:?}");
        std::process::exit(1);
    }
}

/// The "program": what a command-line run does with craft-log, by role.
fn child(role: &str) {
    let dir = std::env::var_os("CRAFT_LOG_TEST_DIR").map(PathBuf::from);
    match role {
        "run" => {
            wait_for_start();
            let _ = craft_log::cli::install(&APP, dir.as_deref(), &[]);
            log::warn!(target: "app", "child {} ran", std::env::var("CRAFT_LOG_TEST_TAG").unwrap_or_default());
            log::logger().flush();
        }
        "fail" => {
            let _ = craft_log::cli::install(&APP, dir.as_deref(), &[]);
            craft_log::cli::failed(&APP, "the reason it failed");
            std::process::exit(1);
        }
        "secret" => {
            let _ = craft_log::cli::install(&APP, dir.as_deref(), &["--token"]);
            log::warn!(target: "app", "connecting with s3cr3t-value");
            craft_log::cli::failed(&APP, "the server refused other-secret");
            std::process::exit(1);
        }
        "echo-fail" => {
            // the program echoes its arguments into its error, as a failing import does
            let _ = craft_log::cli::install(&APP, dir.as_deref(), &[]);
            let args: Vec<String> = std::env::args().skip(1).collect();
            craft_log::cli::failed(&APP, &format!("not found: {}", args.join(", ")));
            std::process::exit(1);
        }
        "capture-panic" => {
            let r = std::thread::spawn(|| {
                let _log = craft_log::testing::capture();
                log::error!(target: "app", "the reason the test failed");
                panic!("deliberate");
            })
            .join();
            assert!(r.is_err());
        }
        other => panic!("unknown role {other}"),
    }
}

/// Many runs started one after another start milliseconds apart; `CRAFT_LOG_TEST_START_AT`
/// (milliseconds since 1970) has them all begin at the same moment.
fn wait_for_start() {
    let Some(at) = std::env::var("CRAFT_LOG_TEST_START_AT").ok().and_then(|v| v.parse::<u64>().ok()) else { return };
    let at = std::time::UNIX_EPOCH + Duration::from_millis(at);
    if let Ok(d) = at.duration_since(std::time::SystemTime::now()) {
        std::thread::sleep(d);
    }
}

/// Creates and returns a unique temporary directory for one process test case.
pub(crate) fn temp_dir(tag: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("craft-log-process-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&d);
    if let Err(err) = std::fs::create_dir_all(&d) {
        panic!("create temp dir {}: {err}", d.display());
    }
    d
}

/// Builds a command that re-executes this binary as the given child `role` with logs in `dir`.
pub(crate) fn me(role: &str, dir: &Path) -> Command {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(err) => panic!("current_exe failed: {err}"),
    };
    let mut c = Command::new(exe);
    c.env("CRAFT_LOG_TEST_CHILD", role).env("CRAFT_LOG_TEST_DIR", dir).env_remove("CRAFT_LOG").env_remove("RUST_LOG").stdin(Stdio::null());
    c
}

/// Wait for `child` at most `limit`; kill it and return `None` when it does not end.
pub(crate) fn wait_at_most(child: &mut std::process::Child, limit: Duration) -> Option<ExitStatus> {
    let t0 = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return Some(s),
            Ok(None) => {}
            Err(err) => panic!("try_wait failed: {err}"),
        }
        if t0.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
