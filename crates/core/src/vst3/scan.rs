use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use soundcraft_vst3_host as host;

use super::types::{Found, PREFIX, ScanReport, WORKER_FLAG, WORKER_TAG};

/// The standard VST3 folders of this machine (macOS: `/Library/Audio/Plug-Ins/VST3` and the
/// user's `~/Library/Audio/Plug-Ins/VST3`).
pub fn default_dirs() -> Vec<PathBuf> {
    host::scan::default_search_paths()
}

/// The `.vst3` bundles under `dirs`, by file system only (nothing is loaded).
pub fn find_bundles(dirs: &[PathBuf]) -> Vec<PathBuf> {
    host::scan::find_bundles(dirs)
}

fn clean(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string()
}

/// The worker side: load `bundle`, return its tagged result lines (effects only; instruments
/// are not listed). Runs in the worker process.
pub fn worker_lines(bundle: &Path) -> String {
    let mut out = String::new();
    for d in host::scan_paths(&[bundle.to_path_buf()]) {
        if d.is_instrument {
            continue;
        }
        out.push_str(&format!("{WORKER_TAG}\t{}\t{}\t{}\t{}\n", clean(&d.id), clean(&d.name), clean(&d.vendor), clean(&d.path.to_string_lossy())));
    }
    out
}

/// The plugins in a worker's output (lines without the tag, or malformed, are ignored).
pub fn parse_worker_output(text: &str) -> Vec<Found> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            if f.next()? != WORKER_TAG {
                return None;
            }
            let (id, name, vendor, path) = (f.next()?, f.next()?, f.next()?, f.next()?);
            (id.starts_with(PREFIX) && !name.is_empty()).then(|| Found { id: id.into(), name: name.into(), vendor: vendor.into(), path: path.into() })
        })
        .collect()
}

/// Run `cmd` as a worker: read its standard output, give it `timeout`, kill it after that.
/// A worker that fails or reports nothing is an `Err` saying why.
pub fn run_worker(mut cmd: Command, timeout: Duration) -> Result<Vec<Found>, String> {
    let mut child =
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| format!("cannot start the scan worker: {e}"))?;
    let mut stdout = child.stdout.take().ok_or("no worker output")?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        let _ = tx.send(String::from_utf8_lossy(&bytes).into_owned());
    });
    match rx.recv_timeout(timeout) {
        Ok(text) => {
            let status = child.wait().map_err(|e| format!("scan worker: {e}"))?;
            let found = parse_worker_output(&text);
            if found.is_empty() && !status.success() { Err(format!("the plugin crashed or failed while loading ({status})")) } else { Ok(found) }
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(format!("the plugin did not answer within {} s and was stopped", timeout.as_secs_f32()))
        }
    }
}

/// Scan `dirs` bundle by bundle with `exe` as the worker (the app's own executable).
pub fn scan_with(exe: &Path, dirs: &[PathBuf], timeout: Duration) -> ScanReport {
    let mut report = ScanReport::default();
    for bundle in find_bundles(dirs) {
        let mut cmd = Command::new(exe);
        cmd.arg(WORKER_FLAG).arg(&bundle);
        match run_worker(cmd, timeout) {
            Ok(found) => {
                for f in found {
                    if !report.plugins.iter().any(|p| p.id == f.id) {
                        report.plugins.push(f);
                    }
                }
            }
            Err(e) => report.skipped.push(format!("{}: {e}", bundle.display())),
        }
    }
    report.plugins.sort_by_key(|p| p.name.to_lowercase());
    report
}
