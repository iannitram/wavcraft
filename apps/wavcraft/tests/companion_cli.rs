//! S5.2 (#1695): the Windows `wavcraft.com` console companion, the release workflow and the three
//! checks wired into CI.
//!
//! The workflow tests parse the YAML (`yaml-rust2`, a dev-dependency of this crate) and look only
//! at live structure: comments are gone after the parse, and a step or job whose `if` is `false`,
//! or that has `continue-on-error: true`, counts as absent. A run line counts when it is a command,
//! so a shell comment line, a trailing `# ...` and a bare `echo`/`printf`/`Write-Host` line do not.
//!
//! The companion (`apps/wavcraft/src/bin/wavcraft_com.rs`, the `wavcraft_com` bin) is a
//! console-subsystem program that runs the `wavcraft.exe` in its own folder with the same arguments,
//! inherited standard handles, and returns that child's exit code. Its behaviour tests run on
//! Windows only; its source checks run everywhere. The test-only variable `WAVCRAFT_COMPANION_EXE`
//! (the code map's "Variables used only by tests, tools and the build" table, beside
//! `WAVCRAFT_EXE`) points the behaviour tests at a companion binary; without it they use the
//! `wavcraft_com` bin cargo builds beside `wavcraft`.

use std::path::PathBuf;
use yaml_rust2::{Yaml, YamlLoader};

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(rel: &str) -> String {
    let path = manifest_dir().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The workflow file `.github/workflows/<name>`, parsed.
fn workflow(name: &str) -> Yaml {
    let text = read(&format!("../../.github/workflows/{name}"));
    let mut docs = YamlLoader::load_from_str(&text).unwrap_or_else(|e| panic!("{name} is not valid YAML: {e}"));
    assert_eq!(docs.len(), 1, "{name} should hold exactly one YAML document");
    docs.remove(0)
}

/// Every workflow under `.github/workflows`, as (file name, parsed document).
fn all_workflows() -> Vec<(String, Yaml)> {
    let dir = manifest_dir().join("../../.github/workflows");
    let entries = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display()));
    let mut out = Vec::new();
    for entry in entries {
        let path = entry.expect("workflow entry").path();
        let is_yaml = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e == "yml" || e == "yaml");
        if is_yaml {
            let name = path.file_name().and_then(|n| n.to_str()).expect("utf-8 file name").to_owned();
            let doc = workflow(&name);
            out.push((name, doc));
        }
    }
    out
}

/// A string value, or "" for anything else.
fn text(node: &Yaml) -> &str {
    node.as_str().unwrap_or("")
}

/// Every string scalar under `node`, keys and values, depth first.
fn strings(node: &Yaml, out: &mut Vec<String>) {
    match node {
        Yaml::String(s) => out.push(s.clone()),
        Yaml::Array(items) => items.iter().for_each(|item| strings(item, out)),
        Yaml::Hash(map) => {
            for (key, value) in map {
                strings(key, out);
                strings(value, out);
            }
        }
        _ => {}
    }
}

fn joined_strings(node: &Yaml) -> String {
    let mut out = Vec::new();
    strings(node, &mut out);
    out.join("\n")
}

/// False for a job or step that can never run or whose failure is ignored.
fn live(node: &Yaml) -> bool {
    let cond = &node["if"];
    let dead_if = match cond {
        Yaml::Boolean(false) => true,
        Yaml::String(s) => {
            let squashed: String = s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
            squashed == "false" || squashed == "${{false}}"
        }
        _ => false,
    };
    let ignored = matches!(node["continue-on-error"], Yaml::Boolean(true));
    !dead_if && !ignored
}

/// The live jobs of a workflow, as (job id, job).
fn jobs(wf: &Yaml) -> Vec<(String, &Yaml)> {
    let map = wf["jobs"].as_hash().expect("the workflow has a `jobs` mapping");
    map.iter().filter(|(_, job)| live(job)).map(|(id, job)| (text(id).to_owned(), job)).collect()
}

/// The live steps of a job.
fn steps(job: &Yaml) -> Vec<&Yaml> {
    job["steps"].as_vec().map(|v| v.iter().filter(|s| live(s)).collect()).unwrap_or_default()
}

/// The command lines of a step's `run`: trimmed, with shell comments, trailing `# ...` and bare
/// `echo`/`printf`/`Write-Host`/`Write-Output` lines (those with no pipe) left out.
fn run_lines(step: &Yaml) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text(&step["run"]).lines() {
        let mut line = raw.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if let Some(i) = line.find(" #") {
            line = line[..i].trim_end();
        }
        let lower = line.to_lowercase();
        let printing = ["echo ", "printf ", "write-host ", "write-output "].iter().any(|p| lower.starts_with(p));
        if printing && !line.contains('|') {
            continue;
        }
        out.push(line.to_owned());
    }
    out
}

/// The whitespace-separated words of a line, quotes stripped.
fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(|w| w.trim_matches(|c| c == '"' || c == '\'').to_owned()).collect()
}

/// True when the workflow runs on pull requests.
fn runs_on_pull_requests(wf: &Yaml) -> bool {
    let on = &wf["on"];
    match on {
        Yaml::String(s) => s == "pull_request",
        Yaml::Array(items) => items.iter().any(|i| text(i) == "pull_request"),
        Yaml::Hash(map) => map.keys().any(|k| text(k) == "pull_request"),
        _ => false,
    }
}

/// The live command lines of every workflow that runs on pull requests, as (file, job, line).
fn pull_request_command_lines() -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for (name, wf) in all_workflows() {
        if !runs_on_pull_requests(&wf) {
            continue;
        }
        for (id, job) in jobs(&wf) {
            for step in steps(job) {
                for line in run_lines(step) {
                    out.push((name.clone(), id.clone(), line));
                }
            }
        }
    }
    out
}

fn assert_ci_runs(program: &str, script: &str) {
    let lines = pull_request_command_lines();
    let hit = lines.iter().any(|(_, _, line)| {
        let w = words(line);
        w.iter().any(|x| x == program) && line.contains(script)
    });
    assert!(hit, "no live step of a pull-request workflow runs `{program} ... {script}`; command lines seen:\n{lines:#?}");
}

// ---- The three checks are wired into CI ----

#[test]
fn the_notices_check_is_wired_into_ci() {
    assert_ci_runs("python3", "tools/notices.py --check");
}

#[test]
fn the_abx_test_is_wired_into_ci() {
    assert_ci_runs("node", "--test tools/abx/abx.test.js");
}

#[test]
fn the_panels_doc_lists_tools_check_is_wired_into_ci() {
    assert_ci_runs("bash", "tools/checks/1003-panels-doc-lists-tools.sh");
}

// ---- release.yml ----

/// The OS families of the release, as (name, word in `runs-on`/matrix, words a step `if` uses).
const OSES: [(&str, &str, [&str; 2]); 3] =
    [("Linux", "ubuntu-", ["linux", "ubuntu"]), ("macOS", "macos-", ["macos", "darwin"]), ("Windows", "windows-", ["windows", "windows"])];

/// True when a step's `if` does not rule out the OS `os` (an `if` that names no OS, or negates
/// one, keeps it).
fn step_applies(step: &Yaml, os: usize) -> bool {
    let cond = text(&step["if"]).to_lowercase();
    if cond.contains('!') {
        return true;
    }
    let named: Vec<usize> = (0..OSES.len()).filter(|&i| OSES[i].2.iter().any(|w| cond.contains(w))).collect();
    named.is_empty() || named.contains(&os)
}

/// The live jobs of `wf` that run on the OS `os` (by `runs-on` or the matrix).
fn jobs_on(wf: &Yaml, os: usize) -> Vec<(String, &Yaml)> {
    jobs(wf)
        .into_iter()
        .filter(|(_, job)| {
            let mut s = joined_strings(&job["runs-on"]);
            s.push('\n');
            s.push_str(&joined_strings(&job["strategy"]["matrix"]));
            s.contains(OSES[os].1)
        })
        .collect()
}

/// The live command lines that run on the OS `os`.
fn lines_on(wf: &Yaml, os: usize) -> Vec<String> {
    let mut out = Vec::new();
    for (_, job) in jobs_on(wf, os) {
        for step in steps(job) {
            if step_applies(step, os) {
                out.extend(run_lines(step));
            }
        }
    }
    out
}

/// The `with.path` text of every live `actions/upload-artifact` step on the OS `os`.
fn uploads_on(wf: &Yaml, os: usize) -> String {
    let mut out = String::new();
    for (_, job) in jobs_on(wf, os) {
        for step in steps(job) {
            if text(&step["uses"]).starts_with("actions/upload-artifact") && step_applies(step, os) {
                out.push_str(&joined_strings(&step["with"]["path"]));
                out.push('\n');
            }
        }
    }
    out
}

#[test]
fn release_yml_runs_on_v_tags_and_as_a_dry_run_on_pull_requests_only() {
    let wf = workflow("release.yml");
    let on = wf["on"].as_hash().expect("release.yml's `on` is a mapping");
    for key in on.keys() {
        let key = text(key);
        assert!(["push", "pull_request", "workflow_dispatch"].contains(&key), "release.yml must not run on `{key}`");
    }
    assert!(runs_on_pull_requests(&wf), "release.yml has no pull_request trigger, so its CI run on the PR cannot be green");
    let push = &wf["on"]["push"];
    let tags: Vec<&str> = push["tags"].as_vec().map(|v| v.iter().map(text).collect()).unwrap_or_default();
    assert!(tags.iter().any(|t| t.starts_with('v')), "release.yml's push trigger has no `v*` tag pattern: {tags:?}");
    let branches: Vec<&str> = push["branches"].as_vec().map(|v| v.iter().map(text).collect()).unwrap_or_default();
    assert!(branches.iter().all(|b| *b == "main"), "release.yml's push trigger may name only the main branch: {branches:?}");
}

#[test]
fn release_yml_is_read_only_except_tag_gated_jobs_in_the_release_environment() {
    let wf = workflow("release.yml");
    let top = &wf["permissions"];
    assert_eq!(text(&top["contents"]), "read", "release.yml's top-level permissions must be `contents: read`");
    assert!(!joined_strings(top).contains("write"), "release.yml's top-level permissions must grant no write");
    for (id, job) in jobs(&wf) {
        let perms = joined_strings(&job["permissions"]);
        let publishes =
            steps(job).iter().any(|s| text(&s["uses"]).contains("action-gh-release") || run_lines(s).iter().any(|l| l.contains("gh release")));
        if !perms.contains("write") && !publishes {
            continue;
        }
        let cond: String = text(&job["if"]).chars().filter(|c| !c.is_whitespace()).collect::<String>().replace('"', "'");
        assert!(
            cond.contains("startsWith(github.ref,'refs/tags/')") || cond.contains("github.ref_type=='tag'"),
            "job `{id}` writes or publishes, so its `if` must limit it to tag pushes; it is {:?}",
            text(&job["if"])
        );
        let env = format!("{}{}", text(&job["environment"]), text(&job["environment"]["name"]));
        assert!(env.contains("release"), "job `{id}` writes or publishes, so it must run in the `release` environment");
    }
}

#[test]
fn release_yml_reads_no_secret_but_the_github_token() {
    let all = joined_strings(&workflow("release.yml"));
    let mut rest = all.as_str();
    while let Some(i) = rest.find("secrets.") {
        let after = &rest[i + "secrets.".len()..];
        let name: String = after.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        assert_eq!(name, "GITHUB_TOKEN", "release.yml reads the secret {name}, which this repository does not have");
        rest = after;
    }
}

#[test]
fn release_yml_uses_only_the_named_actions() {
    let wf = workflow("release.yml");
    let allowed = ["actions/checkout@", "dtolnay/rust-toolchain@", "Swatinem/rust-cache@", "actions/upload-artifact@", "actions/download-artifact@"];
    for (id, job) in jobs(&wf) {
        for step in steps(job) {
            let uses = text(&step["uses"]);
            if !uses.is_empty() {
                assert!(allowed.iter().any(|a| uses.starts_with(a)), "job `{id}` uses `{uses}`, which is not one of {allowed:?}");
            }
        }
    }
}

#[test]
fn release_yml_builds_the_three_bundles() {
    let wf = workflow("release.yml");
    let release_build = |l: &String| l.contains("cargo build") && words(l).iter().any(|w| w == "--release");
    let linux = lines_on(&wf, 0);
    assert!(linux.iter().any(release_build), "no live Linux step runs `cargo build --release`: {linux:#?}");
    assert!(!uploads_on(&wf, 0).trim().is_empty(), "no live Linux step uploads the Linux bundle with actions/upload-artifact");

    let mac = lines_on(&wf, 1);
    assert!(mac.iter().any(|l| l.contains("tools/macos/bundle.sh")), "no live macOS step runs tools/macos/bundle.sh: {mac:#?}");
    let mac_up = uploads_on(&wf, 1);
    assert!(mac_up.contains("WavCraft"), "no live macOS upload names the WavCraft.app bundle (or its archive): {mac_up:?}");

    let win = lines_on(&wf, 2);
    assert!(win.iter().any(release_build), "no live Windows step runs `cargo build --release`: {win:#?}");
    let win_up = uploads_on(&wf, 2);
    for name in ["wavcraft.exe", "wavcraft.com"] {
        assert!(win_up.contains(name), "no live Windows upload names {name}: {win_up:?}");
    }
    assert!(
        win.iter().any(|l| l.contains("wavcraft_com.exe") && l.contains("wavcraft.com")),
        "no live Windows step turns the built wavcraft_com.exe into wavcraft.com: {win:#?}"
    );
}

#[test]
fn release_yml_writes_and_uploads_a_sha256sums_file() {
    let wf = workflow("release.yml");
    let mut writes = false;
    let mut uploads = false;
    for (_, job) in jobs(&wf) {
        for step in steps(job) {
            if run_lines(step).iter().any(|l| (l.contains("sha256sum") || l.contains("shasum -a 256")) && l.contains("SHA256SUMS")) {
                writes = true;
            }
            if text(&step["uses"]).starts_with("actions/upload-artifact") && joined_strings(&step["with"]["path"]).contains("SHA256SUMS") {
                uploads = true;
            }
        }
    }
    assert!(writes, "no live step writes SHA256SUMS with sha256sum or shasum -a 256");
    assert!(uploads, "no live actions/upload-artifact step uploads SHA256SUMS");
}

#[test]
fn release_yml_smoke_runs_inspect_and_mcp_on_every_system() {
    let wf = workflow("release.yml");
    for (os, (name, _, _)) in OSES.iter().enumerate() {
        let lines = lines_on(&wf, os);
        // On Windows the smoke runs go through the console companion, the way a terminal user runs them;
        // the program name is matched without case (the macOS bundle's binary is `WavCraft`).
        let program = if os == 2 { "wavcraft.com" } else { "wavcraft" };
        for sub in ["inspect", "mcp"] {
            let hit = lines.iter().any(|l| l.to_lowercase().contains(program) && words(l).iter().any(|w| w == sub));
            assert!(hit, "no live {name} step runs `{program} {sub}` on the built bundle: {lines:#?}");
        }
    }
}

// ---- The companion's source ----

/// The companion's source with `//` comments removed.
fn companion_code() -> String {
    read("src/bin/wavcraft_com.rs").lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_companion_is_safe_std_only_and_inherits_its_handles() {
    let code = companion_code();
    for banned in
        ["unsafe", "AttachConsole", "AllocConsole", "windows_subsystem", "windows_sys", "winapi", "extern crate", "Stdio::piped", "Stdio::null"]
    {
        assert!(!code.contains(banned), "the companion's code contains `{banned}`; it is a std-only console program that inherits its handles");
    }
    for line in code.lines().map(str::trim).filter(|l| l.starts_with("use ")) {
        assert!(line.starts_with("use std::"), "the companion uses only std, but has `{line}`");
    }
    assert!(code.contains("current_exe"), "the companion finds wavcraft.exe beside itself (std::env::current_exe)");
}

// ---- The code map ----

/// One section of `docs/code-map.md`: from its heading line to the next heading line.
fn code_map_section(heading: &str) -> String {
    let map = read("../../docs/code-map.md");
    let mut out = String::new();
    let mut inside = false;
    for line in map.lines() {
        if line.starts_with("## ") || line.starts_with("### ") {
            inside = line.starts_with(heading);
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

#[test]
fn the_code_map_moves_s5_2_from_planned_to_present() {
    let map = read("../../docs/code-map.md");
    for path in ["apps/wavcraft/src/bin/wavcraft_com.rs", ".github/workflows/release.yml"] {
        let row = format!("| `{path}` |");
        assert!(map.lines().any(|l| l.starts_with(&row)), "the code map has no file row for {path}");
    }
    assert!(map.lines().any(|l| l.starts_with("| `WAVCRAFT_COMPANION_EXE`")), "the code map's test-variable table has no WAVCRAFT_COMPANION_EXE row");
    let planned = code_map_section("## Planned, not on main");
    assert!(!planned.trim().is_empty(), "the code map has no `## Planned, not on main` section");
    assert!(!planned.contains("no console companion binary yet"), "the Planned N2.5/S5.2 row still says there is no console companion:\n{planned}");
    let gaps = code_map_section("### What CI does not cover");
    assert!(!gaps.trim().is_empty(), "the code map has no `### What CI does not cover` section");
    assert!(!gaps.contains("S5.2 adds them"), "the release-build bullet still says S5.2 adds them:\n{gaps}");
    assert!(!gaps.contains("- No release build"), "the release-build bullet still says CI makes no release build:\n{gaps}");
}

// ---- The companion's behaviour (Windows) ----

/// The companion runs only on Windows (the console `.com` beside the windowed `wavcraft.exe`).
#[cfg(windows)]
mod companion {
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output, Stdio};

    fn scratch(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("wavcraft-1695-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("scratch directory");
        path
    }

    /// The companion under test: `WAVCRAFT_COMPANION_EXE` when set, else the `wavcraft_com` bin of
    /// this package, which cargo builds beside the `wavcraft` binary.
    fn companion_exe() -> PathBuf {
        let path = match (std::env::var_os("WAVCRAFT_COMPANION_EXE"), option_env!("CARGO_BIN_EXE_wavcraft_com")) {
            (Some(value), _) => PathBuf::from(value),
            (None, Some(built)) => PathBuf::from(built),
            (None, None) => PathBuf::from(env!("CARGO_BIN_EXE_wavcraft")).with_file_name("wavcraft_com.exe"),
        };
        assert!(path.is_file(), "the companion binary is not built at {}; add the `wavcraft_com` bin or set WAVCRAFT_COMPANION_EXE", path.display());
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

    /// A 16-bit stereo WAV of 20000 frames at 48 kHz.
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

    /// `exe <args...>` with `--session-dir <sessions>` appended, like `tests/cli.rs`'s `run`.
    fn run_exe(exe: &Path, args: &[&str], sessions: &Path) -> Output {
        Command::new(exe)
            .args(args)
            .arg("--session-dir")
            .arg(sessions)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .output()
            .expect("run the companion")
    }

    fn run(args: &[&str], sessions: &Path) -> Output {
        run_exe(&companion_exe(), args, sessions)
    }

    #[test]
    fn the_companion_is_a_console_subsystem_program() {
        // The PE optional header's Subsystem field: 3 is IMAGE_SUBSYSTEM_WINDOWS_CUI (console),
        // 2 is the windowed GUI subsystem that hides output from a terminal.
        let bytes = std::fs::read(companion_exe()).expect("read the companion binary");
        assert_eq!(&bytes[..2], b"MZ", "the companion is not a Windows executable");
        let pe = u32::from_le_bytes(bytes[0x3c..0x40].try_into().expect("e_lfanew")) as usize;
        assert_eq!(&bytes[pe..pe + 4], b"PE\0\0", "the companion has no PE header");
        let optional = pe + 4 + 20;
        let subsystem = u16::from_le_bytes(bytes[optional + 68..optional + 70].try_into().expect("subsystem"));
        assert_eq!(subsystem, 3, "the companion must be a console-subsystem program");
    }

    #[test]
    fn the_companion_forwards_inspect_and_prints_the_properties_rows() {
        let dir = scratch("companion-inspect");
        let sessions = dir.join("sessions");
        std::fs::create_dir(&sessions).expect("sessions folder");
        let src = dir.join("one-second.wav");
        write_silent_wav(&src, 48_000, 2, 48_000);
        let out = run(&["inspect", src.to_str().expect("utf-8 path")], &sessions);
        assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        assert!(out.stderr.is_empty(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        let text = String::from_utf8_lossy(&out.stdout);
        let lines: Vec<&str> = text.lines().collect();
        for wanted in ["Sample rate: 48000 Hz", "Channels: 2", "Bit depth: 16-bit integer", "Format: WAV", "Duration: 0:01.000 (48000 frames)"] {
            assert!(lines.contains(&wanted), "missing line {wanted:?} in {text:?}");
        }
        assert!(lines.iter().any(|l| l.starts_with("Path: ")), "no Path line in {text:?}");
        assert!(std::fs::read_dir(&sessions).expect("read sessions").next().is_none(), "a session was left behind");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_companion_forwards_a_tools_call_over_mcp_stdio() {
        let dir = scratch("companion-mcp");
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
        let mut child = Command::new(companion_exe())
            .args(["mcp"])
            .env("WAVCRAFT_SESSION_DIR", &dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAVCRAFT_CONTROL_PORT")
            .env_remove("WAVCRAFT_CONTROL_TOKEN_FILE")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run the companion");
        let mut stdin = child.stdin.take().expect("child stdin");
        stdin.write_all(input.as_bytes()).expect("write stdin");
        drop(stdin);
        let out = child.wait_with_output().expect("wait for the companion");
        assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        let text = String::from_utf8(out.stdout).expect("utf-8 stdout");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "stdout was: {text}");
        let first: serde_json::Value = serde_json::from_str(lines[0]).expect("first reply is JSON");
        assert_eq!(first["id"], 1);
        let reply: serde_json::Value = serde_json::from_str(lines[1]).expect("second reply is JSON");
        assert_eq!(reply["id"], 2);
        assert_eq!(reply["result"]["isError"], false);
        assert_eq!(reply["result"]["content"][0]["text"], "selection=10-20");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_companion_forwards_the_child_exit_code() {
        let dir = scratch("companion-exit-code");
        let sessions = dir.join("sessions");
        std::fs::create_dir(&sessions).expect("sessions folder");
        let out = run(&["inspect", dir.join("no-such.wav").to_str().expect("utf-8 path")], &sessions);
        assert_eq!(out.status.code(), Some(2), "stdout: {}", String::from_utf8_lossy(&out.stdout));
        assert!(String::from_utf8_lossy(&out.stderr).contains("no-such.wav"), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        assert!(out.stdout.is_empty());
        let bad = run(&["convert", "a.wav", "b.flac", "--nope"], &sessions);
        assert_eq!(bad.status.code(), Some(2), "a refused flag should exit 2 through the companion");
        assert!(String::from_utf8_lossy(&bad.stderr).contains("--nope"), "stderr: {}", String::from_utf8_lossy(&bad.stderr));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_companion_forwards_convert() {
        let dir = scratch("companion-convert");
        let sessions = dir.join("sessions");
        std::fs::create_dir(&sessions).expect("sessions folder");
        let src = dir.join("source.wav");
        let samples = write_wav(&src);
        let flac = dir.join("out.flac");
        let out = run(&["convert", src.to_str().expect("utf-8 path"), flac.to_str().expect("utf-8 path")], &sessions);
        assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        assert!(flac.is_file(), "the companion's convert wrote no output file");
        let doc = wavcraft_core::Document::open(&flac).expect("open the converted file");
        let mut read = vec![0.0; samples.len()];
        doc.state.read(0, 0, &mut read).expect("read samples");
        assert_eq!(read.iter().map(|v| (v * 32768.0).round() as i16).collect::<Vec<_>>(), samples);
        assert!(std::fs::read_dir(&sessions).expect("read sessions").next().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_companion_forwards_run() {
        let dir = scratch("companion-run");
        let sessions = dir.join("sessions");
        std::fs::create_dir(&sessions).expect("sessions folder");
        let src = dir.join("tone.wav");
        write_stereo_tone(&src);
        let script = dir.join("script.txt");
        std::fs::write(&script, "SELECT 1000 2000\nACTION edit.delete\n").expect("write the script");
        let out_path = dir.join("out.wav");
        let out = run(
            &["run", script.to_str().expect("utf-8 path"), src.to_str().expect("utf-8 path"), "-o", out_path.to_str().expect("utf-8 path")],
            &sessions,
        );
        assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        let doc = wavcraft_core::Document::open(&out_path).expect("open the run output");
        assert_eq!(doc.state.len_frames(), 19000);
        drop(doc);
        assert!(std::fs::read_dir(&sessions).expect("read sessions").next().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_companion_runs_the_wavcraft_exe_beside_it_and_fails_cleanly_without_one() {
        // A copy of the companion alone in a folder has no wavcraft.exe to forward to: it does the
        // work by forwarding, not by doing it itself, so it must fail with a message naming the
        // missing program.
        let dir = scratch("companion-alone");
        let sessions = dir.join("sessions");
        std::fs::create_dir(&sessions).expect("sessions folder");
        let alone = dir.join("wavcraft.com");
        std::fs::copy(companion_exe(), &alone).expect("copy the companion");
        let src = dir.join("one-second.wav");
        write_silent_wav(&src, 48_000, 2, 48_000);
        let out = run_exe(&alone, &["inspect", src.to_str().expect("utf-8 path")], &sessions);
        assert_ne!(out.status.code(), Some(0), "the lone companion succeeded with no wavcraft.exe beside it");
        assert!(out.stdout.is_empty(), "stdout: {}", String::from_utf8_lossy(&out.stdout));
        assert!(String::from_utf8_lossy(&out.stderr).contains("wavcraft.exe"), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        let _ = std::fs::remove_dir_all(dir);
    }
}
