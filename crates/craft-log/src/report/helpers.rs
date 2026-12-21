//! External helper program discovery, bounded execution, and background probing.

use std::path::PathBuf;
use std::time::Duration;

use super::UNKNOWN;
use super::privacy::mask_home;

mod run;

pub use run::first_line_of;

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
