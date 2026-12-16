use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn scratch(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("wavcraft-1299-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("scratch directory");
    path
}

fn write_wav(path: &Path) -> Vec<i16> {
    let samples: Vec<i16> = (0..4096).map(|i| ((i * 7919) % 20001) as i16 - 10000).collect();
    let size = (samples.len() * 2) as u32;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + size).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&48_000u32.to_le_bytes());
    bytes.extend_from_slice(&96_000u32.to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&size.to_le_bytes());
    for sample in &samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(path, bytes).expect("source WAV");
    samples
}

/// A 16-bit PCM WAV of silence with the given rate, channel count and frame count.
fn write_silent_wav(path: &Path, rate: u32, channels: u16, frames: u32) {
    let block = channels * 2;
    let size = frames * u32::from(block);
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + size).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
    bytes.extend_from_slice(&block.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&size.to_le_bytes());
    bytes.resize(bytes.len() + size as usize, 0);
    std::fs::write(path, bytes).expect("source WAV");
}

fn run(args: &[&str], sessions: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wavcraft"))
        .args(args)
        .arg("--session-dir")
        .arg(sessions)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("run wavcraft")
}

#[test]
fn wav_to_flac_and_back_is_identical() {
    let dir = scratch("roundtrip");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    let flac = dir.join("middle.flac");
    let out = dir.join("back.wav");
    let samples = write_wav(&src);
    assert!(run(&["convert", src.to_str().unwrap(), flac.to_str().unwrap()], &sessions).status.success());
    assert!(run(&["convert", flac.to_str().unwrap(), out.to_str().unwrap()], &sessions).status.success());
    let doc = wavcraft_core::Document::open(&out).expect("open result");
    let mut read = vec![0.0; samples.len()];
    doc.state.read(0, 0, &mut read).expect("read samples");
    assert_eq!(read.iter().map(|v| (v * 32768.0).round() as i16).collect::<Vec<_>>(), samples);
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_bad_flag_exits_2_with_a_message() {
    let dir = scratch("flag");
    let out = run(&["convert", "a.wav", "b.flac", "--nope"], &dir);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--nope"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_unknown_extension_is_refused() {
    let dir = scratch("extension");
    let src = dir.join("source.wav");
    write_wav(&src);
    let out = run(&["convert", src.to_str().unwrap(), dir.join("out.xyz").to_str().unwrap()], &dir);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no save format"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn no_session_is_left_behind() {
    let dir = scratch("session");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    write_wav(&src);
    assert!(run(&["convert", src.to_str().unwrap(), dir.join("ok.flac").to_str().unwrap()], &sessions).status.success());
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let failed = run(&["convert", src.to_str().unwrap(), dir.join("bad.xyz").to_str().unwrap()], &sessions);
    assert_eq!(failed.status.code(), Some(2));
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_missing_input_exits_2_with_a_message_and_leaves_no_session() {
    let dir = scratch("missing-input");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let out = run(&["convert", dir.join("no-such.wav").to_str().unwrap(), dir.join("out.flac").to_str().unwrap()], &sessions);
    assert_eq!(out.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&out.stderr).trim().is_empty());
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn inspect_prints_the_properties_rows() {
    let dir = scratch("inspect");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("one-second.wav");
    write_silent_wav(&src, 48_000, 2, 48_000);
    let out = run(&["inspect", src.to_str().unwrap()], &sessions);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stderr.is_empty());
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = text.lines().collect();
    for wanted in ["Sample rate: 48000 Hz", "Channels: 2", "Bit depth: 16-bit integer", "Format: WAV", "Duration: 0:01.000 (48000 frames)"] {
        assert!(lines.contains(&wanted), "missing line {wanted:?} in {text:?}");
    }
    assert!(lines.iter().any(|l| l.starts_with("Path: ")), "no Path line in {text:?}");
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn inspect_of_a_missing_file_exits_2_with_its_name() {
    let dir = scratch("inspect-missing");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let out = run(&["inspect", dir.join("no-such.wav").to_str().unwrap()], &sessions);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no-such.wav"));
    assert!(out.stdout.is_empty());
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_unwritable_output_exits_2_with_a_message_and_leaves_no_session() {
    let dir = scratch("unwritable-output");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    write_wav(&src);
    // The folder above the output does not exist, so the save cannot create the file.
    let target = dir.join("no-such-folder").join("out.flac");
    let out = run(&["convert", src.to_str().unwrap(), target.to_str().unwrap()], &sessions);
    assert_eq!(out.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&out.stderr).trim().is_empty());
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// `wavcraft` with `args` and `input` on standard input, the environment cleared of any window or control port.
fn mcp_session(args: &[&str], sessions: &Path, input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_wavcraft"))
        .args(args)
        .env("WAVCRAFT_SESSION_DIR", sessions)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAVCRAFT_CONTROL_PORT")
        .env_remove("WAVCRAFT_CONTROL_TOKEN_FILE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run wavcraft");
    let mut stdin = child.stdin.take().expect("child stdin");
    stdin.write_all(input.as_bytes()).expect("write stdin");
    drop(stdin);
    child.wait_with_output().expect("wait for wavcraft")
}

#[test]
fn mcp_answers_tools_list_on_stdio() {
    let dir = scratch("mcp-tools");
    let input = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        "\n"
    );
    let out = mcp_session(&["mcp"], &dir, input);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).expect("utf-8 stdout");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "stdout was: {text}");
    let first: serde_json::Value = serde_json::from_str(lines[0]).expect("first reply is JSON");
    let second: serde_json::Value = serde_json::from_str(lines[1]).expect("second reply is JSON");
    assert_eq!(first["id"], 1);
    assert_eq!(first["result"]["serverInfo"]["name"], "wavcraft");
    assert_eq!(second["id"], 2);
    assert_eq!(second["result"]["tools"].as_array().map(Vec::len), Some(7));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_runs_a_call_on_stdio() {
    let dir = scratch("mcp-call");
    let wav = dir.join("source.wav");
    write_wav(&wav);
    let open = serde_json::json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "open", "arguments": {"path": wav.to_str().expect("utf-8 path")}}
    });
    let select = serde_json::json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": {"name": "select", "arguments": {"start": 10, "end": 20}}
    });
    let input = format!("{open}\n{select}\n");
    let out = mcp_session(&["mcp"], &dir, &input);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).expect("utf-8 stdout");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "stdout was: {text}");
    let reply: serde_json::Value = serde_json::from_str(lines[1]).expect("second reply is JSON");
    assert_eq!(reply["result"]["isError"], false);
    assert_eq!(reply["result"]["content"][0]["text"], "selection=10-20");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_attach_without_a_port_exits_2() {
    let dir = scratch("mcp-attach");
    let out = mcp_session(&["mcp", "--attach"], &dir, "");
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("WAVCRAFT_CONTROL_PORT"));
    assert!(out.stdout.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_refuses_a_bad_flag() {
    let dir = scratch("mcp-flag");
    let out = mcp_session(&["mcp", "--nope"], &dir, "");
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--nope"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("usage: wavcraft mcp [--attach]"), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A 16-bit stereo WAV of 20000 frames at 48 kHz: channel 0 at frame `i` is `100 * ((i % 100) + 1)`,
/// channel 1 its negative.
fn write_stereo_tone(path: &Path) {
    const FRAMES: u32 = 20_000;
    let data_len = FRAMES * 2 * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&48_000u32.to_le_bytes());
    out.extend_from_slice(&(48_000u32 * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..FRAMES {
        let v = (100 * ((i % 100) + 1)) as i16;
        out.extend_from_slice(&v.to_le_bytes());
        out.extend_from_slice(&(-v).to_le_bytes());
    }
    std::fs::write(path, out).expect("write the stereo tone");
}

#[test]
fn run_applies_a_two_step_script() {
    let dir = scratch("run-two-step");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("tone.wav");
    write_stereo_tone(&src);
    let script = dir.join("script.txt");
    std::fs::write(&script, "SELECT 1000 2000\nACTION edit.delete\n").unwrap();
    let out_path = dir.join("out.wav");
    let out = run(&["run", script.to_str().unwrap(), src.to_str().unwrap(), "-o", out_path.to_str().unwrap()], &sessions);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let doc = wavcraft_core::Document::open(&out_path).expect("open result");
    assert_eq!(doc.state.len_frames(), 19000);
    drop(doc);
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn run_matches_headless_run_script() {
    use wavcraft_automation::{Backend, Request, SaveArgs, headless::Headless};
    let dir = scratch("run-matches");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("tone.wav");
    write_stereo_tone(&src);
    let text = "SELECT 1000 2000\nACTION edit.delete\nSELECT 0 500\nEFFECT invert\nEFFECT gain gain_db=-6.0206\n";
    let script = dir.join("script.txt");
    std::fs::write(&script, text).unwrap();
    let out_path = dir.join("out.wav");
    let out = run(&["run", script.to_str().unwrap(), src.to_str().unwrap(), "-o", out_path.to_str().unwrap()], &sessions);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));

    let other = scratch("run-matches-headless");
    let mut headless = Headless::new(other.join("sessions"));
    headless.execute(&Request::Open(src.clone())).expect("open in Headless");
    headless.run_script(text).expect("run the script in Headless");
    let expected = other.join("expected.wav");
    headless.execute(&Request::Save { path: Some(expected.clone()), args: SaveArgs::default() }).expect("save");
    drop(headless);

    let got = wavcraft_core::Document::open(&out_path).expect("open the run output");
    let want = wavcraft_core::Document::open(&expected).expect("open the Headless output");
    assert_eq!(got.state.len_frames(), 19000);
    assert_eq!(want.state.len_frames(), 19000);
    for ch in 0..2 {
        let mut a = vec![0.0f32; 19000];
        let mut b = vec![0.0f32; 19000];
        got.state.read(ch, 0, &mut a).expect("read run output");
        want.state.read(ch, 0, &mut b).expect("read Headless output");
        assert_eq!(a, b, "channel {ch} differs");
    }
    drop((got, want));
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(other);
}

#[test]
fn a_bad_line_writes_nothing() {
    let dir = scratch("run-bad-line");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("tone.wav");
    write_stereo_tone(&src);
    let script = dir.join("script.txt");
    std::fs::write(&script, "SELECT 0 500\nACTION edit.nope\nSELECT 0 10\n").unwrap();
    let out_path = dir.join("out.wav");
    let out = run(&["run", script.to_str().unwrap(), src.to_str().unwrap(), "-o", out_path.to_str().unwrap()], &sessions);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("line 2"), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert!(!out_path.exists());
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn window_only_flags_with_subcommands_exit_2_and_keep_preferences() {
    let dir = scratch("window-flags-refused");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    write_wav(&src);
    let flac = dir.join("out.flac");

    // Place a sentinel settings.txt in a temporary config directory so we prove
    // `--reset-preferences` with a subcommand never touches preferences.
    let cfg_root = dir.join("cfg");
    let settings_file = if cfg!(target_os = "macos") {
        cfg_root.join("Library").join("Application Support").join("wavcraft").join("settings.txt")
    } else {
        cfg_root.join("wavcraft").join("settings.txt")
    };
    std::fs::create_dir_all(settings_file.parent().unwrap()).unwrap();
    let sentinel = "session_folder = /sentinel/keep\n";
    std::fs::write(&settings_file, sentinel).unwrap();

    let run_with_cfg = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_wavcraft"))
            .args(args)
            .arg("--session-dir")
            .arg(&sessions)
            .env("XDG_CONFIG_HOME", &cfg_root)
            .env("HOME", &cfg_root)
            .env("APPDATA", &cfg_root)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .output()
            .expect("run wavcraft")
    };

    let cases: Vec<(&str, Vec<&str>)> = vec![
        ("--reset-preferences", vec!["--reset-preferences", "convert", src.to_str().unwrap(), flac.to_str().unwrap()]),
        ("--record-now", vec!["--record-now", "inspect", src.to_str().unwrap()]),
        ("--test-hang", vec!["inspect", src.to_str().unwrap(), "--test-hang"]),
        ("--window-size", vec!["--window-size", "800x600", "convert", src.to_str().unwrap(), flac.to_str().unwrap()]),
    ];
    for (flag, args) in cases {
        let out = run_with_cfg(&args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: stdout={}", String::from_utf8_lossy(&out.stdout));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(flag), "{args:?}: stderr={stderr:?}");
    }
    assert!(!flac.exists(), "convert should not run when a window-only flag is given");
    assert_eq!(std::fs::read_to_string(&settings_file).unwrap(), sentinel);
    assert!(std::fs::read_dir(&sessions).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_subcommand_help_flag_prints_its_usage_and_exits_0() {
    let dir = scratch("help");
    for sub in ["run", "convert", "inspect", "mcp"] {
        let out = run(&[sub, "--help"], &dir);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(0), "{sub} --help: {}", String::from_utf8_lossy(&out.stderr));
        assert!(stdout.starts_with(&format!("usage: wavcraft {sub}")), "{sub} --help printed {stdout:?}");
        assert!(out.stderr.is_empty(), "{sub} --help wrote to stderr");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// The bits per sample a WAV file's fmt chunk declares (offset 34 in a plain header).
fn wav_bits(path: &Path) -> u16 {
    let bytes = std::fs::read(path).expect("converted WAV");
    assert_eq!(&bytes[..4], b"RIFF");
    u16::from_le_bytes([bytes[34], bytes[35]])
}

#[test]
fn convert_bits_writes_the_wav_at_that_depth_and_keeps_every_sample() {
    let dir = scratch("bits");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    let out = dir.join("deep.wav");
    let samples = write_wav(&src);
    let result = run(&["convert", src.to_str().unwrap(), out.to_str().unwrap(), "--bits", "24"], &sessions);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    assert_eq!(wav_bits(&out), 24);
    let doc = wavcraft_core::Document::open(&out).expect("open result");
    let mut read = vec![0.0; samples.len()];
    doc.state.read(0, 0, &mut read).expect("read samples");
    assert_eq!(read.iter().map(|v| (v * 32768.0).round() as i16).collect::<Vec<_>>(), samples);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn convert_without_bits_keeps_the_sample_type() {
    let dir = scratch("no-bits");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    let out = dir.join("same.wav");
    write_wav(&src);
    assert!(run(&["convert", src.to_str().unwrap(), out.to_str().unwrap()], &sessions).status.success());
    assert_eq!(wav_bits(&out), 16);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn convert_bits_refuses_a_bad_value_and_writes_nothing() {
    let dir = scratch("bad-bits");
    let sessions = dir.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let src = dir.join("source.wav");
    let out = dir.join("never.wav");
    write_wav(&src);
    for args in [["--bits", "20"], ["--bits", "banana"]] {
        let result = run(&["convert", src.to_str().unwrap(), out.to_str().unwrap(), args[0], args[1]], &sessions);
        assert_eq!(result.status.code(), Some(2), "--bits {}", args[1]);
        assert!(String::from_utf8_lossy(&result.stderr).contains("--bits must be 16, 24 or 32"), "the message names the flag and the choices");
        assert!(!out.exists(), "--bits {} wrote a file", args[1]);
    }
    let missing = run(&["convert", src.to_str().unwrap(), out.to_str().unwrap(), "--bits"], &sessions);
    assert_eq!(missing.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("--bits needs a number"));
    assert!(!out.exists());
    let _ = std::fs::remove_dir_all(dir);
}
