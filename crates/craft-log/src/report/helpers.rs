//! External helper program discovery, bounded execution, and background probing.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::UNKNOWN;
use super::privacy::mask_home;

/// How long `ffmpeg -version` may take before it is given up on.
pub(super) const FFMPEG_TIMEOUT: Duration = Duration::from_secs(3);

/// The ffmpeg helper's value: where `found` is (home masked) and its first version line, or why
/// not.
pub fn ffmpeg_helper(found: Option<PathBuf>) -> String {
    match found {
        None => "not found on PATH".to_owned(),
        Some(p) => {
            let version = first_line_of(&p, &["-version"], FFMPEG_TIMEOUT).unwrap_or_else(|why| format!("{UNKNOWN} ({why})"));
            format!("{} ({version})", mask_home(&p.display().to_string()))
        }
    }
}

/// Probe the helpers on a background thread and log `report: [helpers] ffmpeg: …` at info under
/// `target` when the answer arrives (after [`super::Report::log`], so it follows the report). For a
/// window app, whose window must not wait for `ffmpeg -version`. The handle gives the value
/// (tests); `None` when no thread could be started (nothing is logged then).
pub fn log_helpers_in_background(target: &'static str) -> Option<std::thread::JoinHandle<String>> {
    probe_in_background(target, || ffmpeg_helper(find_on_path("ffmpeg")))
}

/// [`log_helpers_in_background`] with the probe given.
pub fn probe_in_background(target: &'static str, probe: impl FnOnce() -> String + Send + 'static) -> Option<std::thread::JoinHandle<String>> {
    std::thread::Builder::new()
        .name("craft-helpers".into())
        .spawn(move || {
            let value = probe();
            log::info!(target: target, "report: [helpers] ffmpeg: {value}");
            value
        })
        .ok()
}

/// The first file named `program` in a folder on `PATH`.
pub fn find_on_path(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let names: Vec<String> = if cfg!(windows) { vec![format!("{program}.exe")] } else { vec![program.to_owned()] };
    std::env::split_paths(&path).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// Kill `child` and, on unix, the whole process group it leads (it was started with `process_group(0)`),
/// so a background child holding its output goes too; then reap it.
fn kill_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill").args(["-KILL", "--"]).arg(format!("-{}", child.id())).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Most bytes kept from one line of a helper program's output. A longer line is cut here and the rest of it is read and dropped,
/// so one line with no newline cannot grow the buffer without limit.
pub(super) const MAX_LINE_BYTES: usize = 64 * 1024;

/// Read the next line of `r` into `buf`, keeping at most `cap` bytes of it. The bytes past `cap` are read and dropped up to and
/// including the newline. Returns the bytes consumed from `r`, which is 0 only at end of input.
pub(super) fn read_line_capped(r: &mut impl std::io::BufRead, buf: &mut Vec<u8>, cap: usize) -> std::io::Result<usize> {
    let mut consumed = 0;
    loop {
        let available = match r.fill_buf() {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if available.is_empty() {
            return Ok(consumed);
        }
        let (take, line_ends) = match available.iter().position(|&b| b == b'\n') {
            Some(i) => (i + 1, true),
            None => (available.len(), false),
        };
        let room = cap.saturating_sub(buf.len());
        buf.extend_from_slice(&available[..take.min(room)]);
        r.consume(take);
        consumed += take;
        if line_ends {
            return Ok(consumed);
        }
    }
}

/// Run `program args` and return the first line with text it printed, killing it after `timeout`.
/// The timeout bounds reading the program's output too. On Windows it runs without a console
/// window (`CREATE_NO_WINDOW`), so a window app that asks flashes none.
pub fn first_line_of(program: &Path, args: &[&str], timeout: Duration) -> Result<String, String> {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let (tx, rx) = std::sync::mpsc::channel();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut out = std::io::BufReader::new(out);
            let mut line = Vec::new();
            loop {
                line.clear();
                match read_line_capped(&mut out, &mut line, MAX_LINE_BYTES) {
                    Ok(0) => break,
                    Ok(_) => {
                        let text = String::from_utf8_lossy(&line);
                        let text = text.trim_end();
                        if !text.trim().is_empty() {
                            let _ = tx.send(text.to_owned());
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            loop {
                line.clear();
                if !read_line_capped(&mut out, &mut line, MAX_LINE_BYTES).is_ok_and(|n| n != 0) {
                    break;
                }
            }
        });
    } else {
        drop(tx);
    }
    let start = Instant::now();
    let deadline = start + timeout;
    let after_kill = |child: &mut std::process::Child| {
        kill_tree(child);
        rx.recv_timeout(Duration::from_millis(200)).ok().ok_or_else(|| format!("no answer within {} s", timeout.as_secs()))
    };
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                return match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                    Ok(line) => Ok(line),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => after_kill(&mut child),
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err("printed nothing".into()),
                };
            }
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20).min(deadline.saturating_duration_since(Instant::now())));
                continue;
            }
            Ok(None) => {
                return after_kill(&mut child);
            }
            Err(e) => {
                kill_tree(&mut child);
                return Err(e.to_string());
            }
        }
    }
}
