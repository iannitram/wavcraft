//! Sample-by-sample comparison helpers for `ten_tasks`.

use std::path::Path;

use wavcraft_automation::Backend;
use wavcraft_automation::headless::Headless;
use wavcraft_core::doc::edit::Crossfades;

/// Frames per comparison chunk: the checker never holds a whole file in memory.
const CHUNK: usize = 4096;

/// Open `file` in a fresh headless backend that keeps its sessions under `sessions`. `None` when
/// the file cannot be opened.
fn open_reader(file: &Path, sessions: &Path) -> Option<Headless> {
    let mut head = Headless::with_crossfades(sessions, Crossfades::NONE);
    let reply = head.answer_line(&format!("OPEN {}", file.display()));
    (reply == "OK").then_some(head)
}

/// Whether two open documents have the same channels, frames and 16-bit samples.
fn same_samples(got: &Headless, want: &Headless) -> Result<bool, String> {
    let (Some(g), Some(w)) = (got.document(), want.document()) else {
        return Ok(false);
    };
    let frames = g.len_frames();
    if g.channel_count() != w.channel_count() || frames != w.len_frames() {
        return Ok(false);
    }
    let mut a = vec![0.0f32; CHUNK];
    let mut b = vec![0.0f32; CHUNK];
    let mut start = 0u64;
    while start < frames {
        let n = CHUNK.min((frames - start) as usize);
        for ch in 0..g.channel_count() {
            let na = g.read(ch, start, &mut a[..n]).map_err(|e| format!("{e:?}"))?;
            let nb = w.read(ch, start, &mut b[..n]).map_err(|e| format!("{e:?}"))?;
            if na != n || nb != n {
                return Ok(false);
            }
            for (x, y) in a[..n].iter().zip(&b[..n]) {
                if (x * 32_768.0).round() as i32 != (y * 32_768.0).round() as i32 {
                    return Ok(false);
                }
            }
        }
        start += n as u64;
    }
    Ok(true)
}

/// Compare the ten files in `dir` with fresh references. Returns how many match and the names
/// that differ (a missing or unreadable file counts as differing).
pub(super) fn check_in(dir: &Path, scratch: &Path) -> Result<(usize, Vec<String>), String> {
    let reference = scratch.join("reference");
    let sessions = scratch.join("sessions");
    std::fs::create_dir_all(&reference).map_err(|e| format!("make {}: {e}", reference.display()))?;
    std::fs::create_dir_all(&sessions).map_err(|e| format!("make {}: {e}", sessions.display()))?;
    super::write_all(&reference)?;
    let mut same = 0;
    let mut differs = Vec::new();
    for name in super::NAMES {
        let want = open_reader(&reference.join(name), &sessions).ok_or_else(|| format!("the reference {name} did not open"))?;
        let matches = match open_reader(&dir.join(name), &sessions) {
            Some(got) => same_samples(&got, &want)?,
            None => false,
        };
        if matches {
            same += 1;
        } else {
            differs.push(name.to_string());
        }
    }
    Ok((same, differs))
}
