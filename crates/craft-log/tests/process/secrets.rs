//! Whole-process checks that secret arguments, URL credentials, and secret environment switch
//! values never reach the log file or standard error.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::{me, temp_dir};

/// A secret argument (`--token <value>`, `--token=<value>`): its value is never written, in the
/// command line, in any later line (the failing run's error included), in text or JSON, in the
/// file or in the copy on standard error.
pub(crate) fn a_secret_argument_is_never_logged() {
    for json in ["0", "1"] {
        let dir = temp_dir("secret");
        let out = me("secret", &dir)
            .args(["export", "--token", "s3cr3t-value", "--token=other-secret", "x"])
            .env("CRAFT_LOG_JSON", json)
            .env("CRAFT_LOG_STDERR", "1")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        let log = std::fs::read_to_string(dir.join("app-cli.log")).unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        for (what, text) in [("log", log.as_str()), ("stderr", &*stderr)] {
            assert!(!text.contains("s3cr3t-value") && !text.contains("other-secret"), "JSON {json}, {what}: {text}");
            assert!(text.contains("export --token *** --token=*** x"), "JSON {json}, {what}: {text}");
            assert!(text.contains("connecting with ***") && text.contains("the server refused ***"), "JSON {json}, {what}: {text}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Arguments nobody named as secret: a URL's password, a token used as a URL's user name, and a
/// stray argument equal to a secret environment switch's value never reach the log, in the
/// command line or in the failing run's error.
pub(crate) fn a_url_password_or_a_secret_switchs_value_is_never_logged() {
    let dir = temp_dir("url-env");
    let out = me("echo-fail", &dir)
        .args(["import", "https://sam:hunter22pw@example.com/a.mp4", "https://ghp_tokenuser1@example.com/b", "tok-envsecret-123"])
        .env("APP_SERVICE_TOKEN", "tok-envsecret-123")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let log = std::fs::read_to_string(dir.join("app-cli.log")).unwrap();
    for s in ["hunter22pw", "ghp_tokenuser1", "tok-envsecret-123"] {
        assert!(!log.contains(s), "{s}: {log}");
    }
    assert!(log.contains("import https://sam:***@example.com/a.mp4 https://***@example.com/b ***"), "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}
