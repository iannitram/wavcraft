use std::process::Command;
use std::time::{Duration, Instant};

use super::helpers::{FFMPEG_TIMEOUT, MAX_LINE_BYTES, read_line_capped};
use super::*;

#[test]
fn a_long_line_with_no_newline_keeps_at_most_the_cap() {
    let mut input = std::io::Cursor::new(vec![b'x'; 10 << 20]);
    let mut buf = Vec::new();
    let n = read_line_capped(&mut input, &mut buf, MAX_LINE_BYTES).unwrap();
    assert_eq!(n, 10 << 20, "every byte of the line is consumed");
    assert_eq!(buf.len(), MAX_LINE_BYTES, "only the cap is kept");
    buf.clear();
    assert_eq!(read_line_capped(&mut input, &mut buf, MAX_LINE_BYTES).unwrap(), 0, "then end of input");
}

#[test]
fn the_line_after_a_long_one_is_read_whole() {
    let mut data = vec![b'x'; 200 << 10];
    data.extend_from_slice(b"\nok\n");
    let mut input = std::io::Cursor::new(data);
    let mut buf = Vec::new();
    assert_eq!(read_line_capped(&mut input, &mut buf, MAX_LINE_BYTES).unwrap(), (200 << 10) + 1);
    assert_eq!(buf.len(), MAX_LINE_BYTES);
    buf.clear();
    assert_eq!(read_line_capped(&mut input, &mut buf, MAX_LINE_BYTES).unwrap(), 3);
    assert_eq!(buf, b"ok\n");
}

/// Fails every other read with `Interrupted`, as a signal can.
struct FlakyReader {
    inner: std::io::Cursor<Vec<u8>>,
    calls: usize,
}

impl std::io::Read for FlakyReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.calls += 1;
        if self.calls.is_multiple_of(2) {
            return Err(std::io::ErrorKind::Interrupted.into());
        }
        self.inner.read(buf)
    }
}

#[test]
fn a_line_split_over_several_reads_is_capped_and_joined_correctly() {
    // A 4-byte buffer makes every line arrive over several fill_buf calls, and every other read is interrupted.
    let mut data = vec![b'a'; 30];
    data.extend_from_slice(b"\nbc\n");
    data.extend_from_slice(&[b'd'; 9]);
    data.extend_from_slice(b"\n");
    data.extend_from_slice(b"eeeeeeee\n");
    data.extend_from_slice(b"ff\n");
    let mut input = std::io::BufReader::with_capacity(4, FlakyReader { inner: std::io::Cursor::new(data), calls: 0 });
    let mut lines = Vec::new();
    loop {
        let mut buf = Vec::new();
        let n = read_line_capped(&mut input, &mut buf, 9).unwrap();
        if n == 0 {
            break;
        }
        lines.push((n, buf));
    }
    assert_eq!(
        lines,
        vec![(31, b"aaaaaaaaa".to_vec()), (3, b"bc\n".to_vec()), (10, b"ddddddddd".to_vec()), (9, b"eeeeeeee\n".to_vec()), (3, b"ff\n".to_vec()),]
    );
}

#[test]
fn short_lines_are_read_unchanged() {
    let mut input = std::io::Cursor::new(b"a\nbb\nno newline".to_vec());
    let mut buf = Vec::new();
    assert_eq!(read_line_capped(&mut input, &mut buf, MAX_LINE_BYTES).unwrap(), 2);
    assert_eq!(buf, b"a\n");
    buf.clear();
    assert_eq!(read_line_capped(&mut input, &mut buf, MAX_LINE_BYTES).unwrap(), 3);
    assert_eq!(buf, b"bb\n");
    buf.clear();
    assert_eq!(read_line_capped(&mut input, &mut buf, MAX_LINE_BYTES).unwrap(), 10);
    assert_eq!(buf, b"no newline");
}

#[test]
fn empty_input_is_end_of_input() {
    let mut input = std::io::Cursor::new(Vec::new());
    let mut buf = Vec::new();
    assert_eq!(read_line_capped(&mut input, &mut buf, MAX_LINE_BYTES).unwrap(), 0);
    assert!(buf.is_empty());
}

#[test]
fn masking_replaces_the_home_folder_only_where_a_path_continues() {
    let home = Some("/home/deck");
    assert_eq!(mask_with("/home/deck/dev/x and /home/deck", home), "~/dev/x and ~");
    assert_eq!(mask_with("/home/deckard/x", home), "/home/deckard/x");
    assert_eq!(mask_with("FILMCRAFT_DATA_DIR=/home/deck/a:/home/deck/b", home), "FILMCRAFT_DATA_DIR=~/a:~/b");
    assert_eq!(mask_with("C:\\Users\\sam\\AppData", Some("C:\\Users\\sam\\")), "~\\AppData");
    assert_eq!(mask_with("/x", None), "/x");
    assert_eq!(mask_with("/x", Some("/")), "/x", "a root home masks nothing");
}

#[test]
fn the_home_folder_is_masked_before_any_character_that_cannot_continue_its_name() {
    let home = Some("/home/deck");
    for (text, want) in [
        ("see /home/deck.", "see ~."),
        ("[/home/deck]", "[~]"),
        ("<path>/home/deck</path>", "<path>~</path>"),
        ("a=/home/deck&b=1", "a=~&b=1"),
        ("/home/deck\nnext", "~\nnext"),
        ("/home/deck\tx", "~\tx"),
        ("{\"dir\":\"/home/deck\"}", "{\"dir\":\"~\"}"),
        ("/home/deck|/home/deck=", "~|~="),
    ] {
        assert_eq!(mask_with(text, home), want, "{text:?}");
    }
    // another user's folder whose name starts the same is not this home
    assert_eq!(mask_with("/home/deck_2/x /home/deck-old /home/deck9", home), "/home/deck_2/x /home/deck-old /home/deck9");
}

#[test]
fn windows_fields_come_from_the_environment_and_ver() {
    let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(a, _)| *a == k).map(|(_, v)| (*v).to_owned());
    assert_eq!(
        windows_processor(&env(&[("PROCESSOR_IDENTIFIER", "AMD64 Family 26 Model 112 Stepping 0, AuthenticAMD ")])),
        "AMD64 Family 26 Model 112 Stepping 0, AuthenticAMD"
    );
    assert_eq!(windows_processor(&env(&[])), "");
    assert_eq!(windows_version("\r\nMicrosoft Windows [Version 10.0.26100.4652]\r\n").as_deref(), Some("Windows 10.0.26100.4652"));
    assert_eq!(windows_version("Microsoft Windows [Versión 10.0.19045.5965]"), None, "a translated word: no version");
    assert_eq!(windows_version(""), None);
    assert_eq!(gib(64 << 30), "64.0 GiB");
}

#[cfg(windows)]
#[test]
fn a_report_on_windows_names_the_processor_and_the_version_line() {
    let app = crate::App { name: "app", version: "1.0.0", ours: "app", default_filter: "warn" };
    let r = Report::new(&app);
    assert_ne!(r.get("processor", "model"), Some(UNKNOWN), "PROCESSOR_IDENTIFIER is always set on Windows");
    assert!(r.get("system", "operating system").is_some_and(|v| v.starts_with("Windows")), "{:?}", r.get("system", "operating system"));
}

#[test]
fn os_release_names_steamos_with_its_build() {
    let steamos = "NAME=\"SteamOS\"\nPRETTY_NAME=\"SteamOS\"\nVERSION_ID=\"3.8\"\nBUILD_ID=\"20260930.1\"\nVARIANT_ID=steamdeck\nID=steamos\n";
    assert_eq!(os_name(steamos), "SteamOS 3.8 (build 20260930.1) [steamdeck]");
    assert_eq!(os_name("NAME=Fedora Linux\nVERSION_ID=41\n"), "Fedora Linux 41");
    assert_eq!(os_name("PRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nVERSION_ID=\"24.04\"\n"), "Ubuntu 24.04.1 LTS");
    assert_eq!(os_name(""), "");
}

#[test]
fn cpuinfo_and_meminfo() {
    let cpu = "processor\t: 0\nvendor_id\t: AuthenticAMD\nmodel name\t: AMD RYZEN AI MAX+ 395 w/ Radeon 8060S\nprocessor\t: 1\nmodel name\t: AMD RYZEN AI MAX+ 395 w/ Radeon 8060S\n";
    assert_eq!(cpu_model(cpu), "AMD RYZEN AI MAX+ 395 w/ Radeon 8060S");
    assert_eq!(cpu_model("processor : 0\nHardware : BCM2835\n"), "BCM2835");
    let mem = "MemTotal:       65536000 kB\nMemFree:         1000 kB\nMemAvailable:   32768000 kB\n";
    assert_eq!(meminfo(mem), ("62.5 GiB".into(), "31.2 GiB".into()));
    assert_eq!(meminfo("nothing"), (String::new(), String::new()));
}

#[test]
fn session_and_locale_from_the_environment() {
    let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(a, _)| *a == k).map(|(_, v)| (*v).to_owned());
    assert_eq!(session(&env(&[("XDG_SESSION_TYPE", "wayland"), ("XDG_CURRENT_DESKTOP", "KDE")])), "wayland, KDE");
    assert_eq!(session(&env(&[("XDG_SESSION_TYPE", "wayland"), ("SteamGamepadUI", "1")])), "SteamOS Game Mode (gamescope)");
    assert_eq!(session(&env(&[("XDG_CURRENT_DESKTOP", "gamescope")])), "SteamOS Game Mode (gamescope)");
    assert_eq!(session(&env(&[("DISPLAY", ":0")])), "x11");
    if !cfg!(windows) {
        assert_eq!(session(&env(&[])), "unknown");
    }
    assert_eq!(locale(&env(&[("LANG", "en_US.UTF-8")])), "en_US.UTF-8");
    assert_eq!(locale(&env(&[("LANG", "")])), "unknown");
}

#[test]
fn switches_are_ours_and_sorted() {
    let vars: Vec<(String, String)> =
        [("PATH", "/bin"), ("FILMCRAFT_DATA_DIR", "/d"), ("CRAFT_LOG", "debug"), ("RUST_LOG", "info"), ("WGPU_BACKEND", "vulkan")]
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect();
    let got: Vec<String> = switches(&vars, &["FILMCRAFT_", "WGPU_"], &[]).into_iter().map(|(k, v)| format!("{k}={v}")).collect();
    assert_eq!(got, ["CRAFT_LOG=debug", "FILMCRAFT_DATA_DIR=/d", "RUST_LOG=info", "WGPU_BACKEND=vulkan"]);
}

#[test]
fn a_secret_switch_shows_only_that_it_is_set() {
    let vars: Vec<(String, String)> = [("APP_CONTROL_TOKEN", "s3cr3t-value"), ("APP_DATA_DIR", "/d"), ("APP_REMOTE", "hunter2")]
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect();
    let got: Vec<String> = switches(&vars, &["APP_"], &["APP_REMOTE"]).into_iter().map(|(k, v)| format!("{k}={v}")).collect();
    assert!(!got.iter().any(|l| l.contains("s3cr3t-value") || l.contains("hunter2")), "{got:?}");
    // named in the list, or by its name
    assert_eq!(got, ["APP_CONTROL_TOKEN=set (***)", "APP_DATA_DIR=/d", "APP_REMOTE=set (***)"]);
}

#[test]
fn secret_names_beyond_token_and_password_are_caught() {
    for name in ["APP_APIKEY", "APP_SIGNING_KEY", "APP_DB_PASS", "APP_SMTP_PWD", "APP_BEARER", "APP_COOKIE", "APP_PRIVATE_KEY_PEM"] {
        assert!(is_secret_name(name), "{name}");
    }
    for name in ["APP_DATA_DIR", "APP_KEYFRAMES", "APP_BYPASS_CACHE", "APP_PASSES", "WGPU_BACKEND"] {
        assert!(!is_secret_name(name), "{name}");
    }
}

#[test]
fn the_home_folder_comes_from_the_platforms_own_variables() {
    let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(a, _)| *a == k).map(|(_, v)| (*v).to_owned());
    // Windows does not set HOME: USERPROFILE, HOMEDRIVE + HOMEPATH, in both slash styles
    let win = env(&[("USERPROFILE", "C:\\Users\\sam"), ("HOMEDRIVE", "D:"), ("HOMEPATH", "\\Users\\sam")]);
    let homes = home_folders(&win, true);
    assert_eq!(homes, ["C:\\Users\\sam", "C:/Users/sam", "D:\\Users\\sam", "D:/Users/sam"]);
    assert_eq!(
        mask_homes("C:\\Users\\sam\\AppData c:\\users\\SAM\\x C:/Users/sam/y D:\\Users\\sam. C:\\Users\\sama", &homes, true),
        "~\\AppData ~\\x ~/y ~. C:\\Users\\sama"
    );
    // Git Bash's HOME is masked too
    assert!(home_folders(&env(&[("USERPROFILE", "C:\\Users\\sam"), ("HOME", "/c/Users/sam")]), true).contains(&"/c/Users/sam".to_owned()));
    // Unix: HOME only
    assert_eq!(home_folders(&env(&[("HOME", "/home/deck/"), ("USERPROFILE", "x:\\y")]), false), ["/home/deck"]);
    assert!(home_folders(&env(&[("HOME", "/")]), false).is_empty());
}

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
    for (s, k) in
        [("app", "commit"), ("system", "kernel"), ("system", "session"), ("processor", "threads"), ("memory", "total"), ("helpers", "ffmpeg")]
    {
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
