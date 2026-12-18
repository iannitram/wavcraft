//! Log file opening, roll-over locking, non-blocking append options, and mid-line detection.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// The command-line log's cap: past it a run writes only error lines; at the next run it becomes
/// `<app>-cli.1.log`.
pub const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
/// A run starts a new file when the log has less room left than this, so the `log:` line of a
/// failing run points at a file that holds its lines.
pub const RUN_ROOM_BYTES: u64 = 64 * 1024;
/// Past the cap, error lines are still written, up to this much more (an error flood cannot fill
/// the disk).
pub const ERROR_ROOM_BYTES: u64 = 1024 * 1024;

/// Whether a log of `len` bytes has too little room for another run.
pub fn too_full(len: u64) -> bool {
    len > MAX_FILE_BYTES - RUN_ROOM_BYTES
}

/// `<app>-cli.log`
pub fn file_name(app: &str) -> String {
    format!("{app}-cli.log")
}

/// Open `<dir>/<app>-cli.log` for appending, first moving one without room for a run
/// ([`too_full`]) to `<app>-cli.1.log` (replacing the older one). Returns the path, the file and
/// the bytes already in it.
pub fn open(dir: &Path, app: &str) -> std::io::Result<(PathBuf, File, u64)> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(file_name(app));
    if std::fs::metadata(&path).is_ok_and(|m| too_full(m.len())) {
        roll_over(dir, app, &path);
    }
    let file = open_append(&path)?;
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    Ok((path, file, len))
}

/// A roll-over lock older than this was left by a run that died holding it.
pub const LOCK_STALE: Duration = Duration::from_secs(10);
/// How long a run waits for another run's roll-over before appending without one.
pub(super) const LOCK_WAIT: Duration = Duration::from_secs(2);

/// Move a log without room for a run to `<app>-cli.1.log`, safely when many runs start at once
/// (one check starts hundreds): under `<app>-cli.lock`, and only if the log is still too full once
/// the lock is held, so a run that saw the full log before another run moved it does not then
/// move the fresh one over it. Without the lock (another run holds it past [`LOCK_WAIT`]) nothing
/// moves: the run appends to the full log, where its error lines still land.
fn roll_over(dir: &Path, app: &str, path: &Path) {
    let Some(_lock) = Lock::take(&dir.join(format!("{app}-cli.lock"))) else { return };
    if std::fs::metadata(path).is_ok_and(|m| m.is_file() && too_full(m.len())) {
        let _ = std::fs::rename(path, dir.join(format!("{app}-cli.1.log")));
    }
}

/// A lock file made with `create_new` (atomic everywhere, network folders included), removed when
/// dropped. One older than [`LOCK_STALE`] is taken over.
pub(super) struct Lock(PathBuf);

impl Lock {
    pub(super) fn take(path: &Path) -> Option<Lock> {
        let start = Instant::now();
        loop {
            match OpenOptions::new().write(true).create_new(true).open(path) {
                Ok(_) => return Some(Lock(path.to_path_buf())),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    if stale(path) {
                        // moved aside under a name of our own first: of two runs that both found it
                        // stale, only one moves it, and neither removes a lock just taken anew
                        let aside = path.with_extension(format!("stale-{}", std::process::id()));
                        if std::fs::rename(path, &aside).is_ok() {
                            let _ = std::fs::remove_file(&aside);
                        }
                        continue;
                    }
                    if start.elapsed() > LOCK_WAIT {
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(_) => return None,
            }
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn stale(path: &Path) -> bool {
    std::fs::metadata(path).and_then(|m| m.modified()).is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|age| age > LOCK_STALE))
}

/// Open `path` for appending without ever waiting on it. Opening a FIFO for writing waits for a
/// reader, so a FIFO in place of the log would hang every command: an existing file is opened only
/// when it is a regular file (a FIFO, a device or a folder is refused), and an absent one is made
/// with `create_new`, which never opens something put there in the meantime. On Linux the open
/// also carries `O_NONBLOCK`, which closes the gap between the check and the open (a FIFO swapped
/// in then fails at once instead of waiting); for a regular file it changes nothing.
pub fn open_append(path: &Path) -> std::io::Result<File> {
    use std::io::{Error, ErrorKind};
    for _ in 0..3 {
        let file = match std::fs::metadata(path) {
            Ok(m) if m.is_file() => append_options(false).open(path)?,
            Ok(_) => return Err(Error::other(format!("{} is not a regular file", path.display()))),
            Err(e) if e.kind() == ErrorKind::NotFound => match append_options(true).open(path) {
                Ok(f) => f,
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue, // made by another run just now
                Err(e) => return Err(e),
            },
            Err(e) => return Err(e),
        };
        // what was opened, in case it was swapped between the check and the open
        return if file.metadata()?.is_file() { Ok(file) } else { Err(Error::other(format!("{} is not a regular file", path.display()))) };
    }
    Err(Error::other(format!("{} kept appearing and vanishing", path.display())))
}

/// Append (and create only when `create_new`), never blocking where the platform allows.
pub(super) fn append_options(create_new: bool) -> OpenOptions {
    let mut o = OpenOptions::new();
    o.append(true).create_new(create_new);
    nonblocking(&mut o);
    o
}

/// `O_NONBLOCK` (0o4000 in Linux's generic flag values, which these architectures use; there is no
/// `libc` here to name it): a FIFO without a reader then fails to open instead of waiting.
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "x86", target_arch = "aarch64", target_arch = "arm", target_arch = "riscv64")
))]
pub(crate) fn nonblocking(o: &mut OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;
    o.custom_flags(0o4000);
}

/// Elsewhere only the regular-file check guards the open.
#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "x86", target_arch = "aarch64", target_arch = "arm", target_arch = "riscv64")
)))]
pub(crate) fn nonblocking(_: &mut OpenOptions) {}

/// Whether the file at `path` is not empty and does not end in a newline.
pub(super) fn ends_mid_line(path: &Path) -> bool {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let mut options = OpenOptions::new();
    options.read(true);
    nonblocking(&mut options);
    let Ok(mut f) = options.open(path) else { return false };
    if !f.metadata().is_ok_and(|m| m.is_file() && m.len() > 0) || f.seek(SeekFrom::End(-1)).is_err() {
        return false;
    }
    let mut last = [0u8; 1];
    f.read_exact(&mut last).is_ok() && last[0] != b'\n'
}
