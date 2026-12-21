//! Bounded subprocess execution for external helper discovery.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::{MAX_LINE_BYTES, read_line_capped};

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
