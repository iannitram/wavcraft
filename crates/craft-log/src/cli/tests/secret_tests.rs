//! CLI logger argument, URL password, and environment secret masking tests.

use log::Log;

use super::super::*;
use super::{rec, temp_dir};

#[test]
fn secret_arguments_show_as_stars_wherever_they_appear() {
    let args: Vec<String> = ["prog", "--token", "s3cr3t", "--token=0th3r", "--name", "s3cr3t-ish", "--token"].iter().map(|s| (*s).to_owned()).collect();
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
