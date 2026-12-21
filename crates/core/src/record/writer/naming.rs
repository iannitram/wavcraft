//! Recording marker files and UTC take filename formatting.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::super::format::RecFormat;

/// Suffix of the marker file beside a take that has not been finished: `Take ….wav.recording`.
/// It is made with the take and removed only when the header is final, so a crashed take is the
/// one that still has it (see `take_recovery`). It holds the format as text and is locked by the
/// recording process while the take runs, which tells a live take from a dead one.
pub const MARKER_SUFFIX: &str = ".recording";

/// The marker's path for a take.
pub fn marker_path(take: &Path) -> PathBuf {
    let mut name = take.as_os_str().to_os_string();
    name.push(MARKER_SUFFIX);
    PathBuf::from(name)
}

pub(super) struct Marker {
    pub(super) file: File,
    pub(super) path: PathBuf,
}

/// Make the marker for a take just created and lock it. A take whose marker cannot be made is
/// still recorded (it is logged), it just is not offered after a crash.
pub(super) fn make_marker(take: &Path, fmt: RecFormat) -> Option<Marker> {
    let path = marker_path(take);
    let text = format!("WavCraft unfinished take\nrate={}\nch={}\nbits={}\n", fmt.rate, fmt.channels, fmt.bits);
    let made = std::fs::OpenOptions::new().write(true).read(true).create(true).truncate(true).open(&path).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        // Held until the process ends; a refused lock only means the take looks live to others.
        let _ = f.try_lock();
        Ok(f)
    });
    match made {
        Ok(file) => Some(Marker { file, path }),
        Err(e) => {
            log::warn!(target: "wavcraft", "recording: cannot make {}: {e}; this take will not be offered for recovery after a crash", path.display());
            None
        }
    }
}

/// `Take 2026-10-20 14.03.22` for a Unix time in seconds (UTC).
pub fn take_stem(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let secs = unix_secs % 86_400;
    // Civil date from days since 1970-01-01 (Hinnant's algorithm, public domain).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("Take {year:04}-{month:02}-{day:02} {:02}.{:02}.{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}
