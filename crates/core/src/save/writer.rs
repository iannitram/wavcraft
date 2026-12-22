//! Core save pipeline entry point delegating container streaming to child submodules.

mod streams;
mod wav;

use std::io;
use std::path::Path;

use crate::doc::DocState;
use crate::mp3_options::mp3_check;

use self::streams::write_stream;
use super::api::Hooks;
use super::formats::{Container, Part, SampleType, SaveError, SaveFormat};
use super::pcm::cancelled;
use super::target;
use super::temp::{TempFile, remove_leftover_temps};

/// Validate `part`/`format`/`ty`, write through an exclusive temp file, and atomically replace
/// `target`, or the file it links to, keeping that file's permission bits.
pub(super) fn save_inner(
    doc: &DocState,
    target: &Path,
    format: SaveFormat,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
) -> Result<(), SaveError> {
    if part.frames.start > part.frames.end || part.frames.end > doc.len_frames() || part.channels.iter().any(|&ch| ch >= doc.channel_count()) {
        return Err(SaveError::Io(io::Error::new(io::ErrorKind::InvalidInput, "invalid document part")));
    }
    let frames = part.frames.end.saturating_sub(part.frames.start);
    if frames == 0 || part.channels.is_empty() {
        return Err(SaveError::Empty);
    }
    if !format.accepts(ty) {
        return Err(SaveError::Unsupported(format!("{} cannot hold {} samples", format.name(), ty.describe())));
    }
    if format == SaveFormat::Mp3 {
        // Checked before the temporary file is made, so a refused save leaves no file behind.
        let channels = u16::try_from(part.channels.len()).unwrap_or(u16::MAX);
        mp3_check(doc.sample_rate(), channels, hooks.mp3).map_err(SaveError::Unsupported)?;
    }
    // A link is followed, so the temporary file and the rename are the real file's.
    let real = target::resolve(target).map_err(SaveError::Io)?;
    remove_leftover_temps(&real);
    // Over an existing file, owner-only until it has that file's permission bits.
    let tmp = TempFile::create(&real, real.is_file()).map_err(SaveError::Io)?;
    let TempFile { path: tmp, file } = tmp;
    // Written through the handle made by the exclusive create, never reopened by name.
    let (file, written) = match write_stream(doc, file, format, ty, part, progress, hooks) {
        Ok(done) => done,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            if e.kind() == io::ErrorKind::Interrupted && cancelled(hooks) {
                log::info!(target: "wavcraft_core::save", "save to {} cancelled, the file is unchanged", target.display());
                return Err(SaveError::Cancelled);
            }
            log::warn!(target: "wavcraft_core::save", "save to {} failed, the file is unchanged: {e}", target.display());
            return Err(SaveError::Io(e));
        }
    };
    if let Err(e) = target::keep_access(&real, &file, false).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(&tmp);
        log::warn!(target: "wavcraft_core::save", "could not keep the permissions of {}, the file is unchanged: {e}", target.display());
        return Err(SaveError::Io(io::Error::new(e.kind(), format!("could not keep the file's permissions ({e}); it is unchanged"))));
    }
    if let Err(e) = std::fs::rename(&tmp, &real) {
        drop(file);
        // The Windows dev machine's review (2026-10-19): a failed save leaves nothing behind. The target is
        // untouched (the rename did not happen) and this save's temporary file goes too.
        let _ = std::fs::remove_file(&tmp);
        log::warn!(target: "wavcraft_core::save", "could not replace {}, the file is unchanged: {e}", target.display());
        return Err(SaveError::Io(io::Error::new(e.kind(), format!("could not replace the file ({e}); it is unchanged"))));
    }
    drop(file);
    // The file on disk now holds the chunks at new places: later saves copy from there. Only a
    // WAV has a chunk table (`written`); an AIFF or FLAC is looked through again for its tags. A
    // file in another format than the source's holds none of them, and neither does one saved
    // without metadata, so those are not recorded.
    if hooks.relocate && hooks.metadata && SaveFormat::from_file_format(doc.source().format) == Some(format) {
        doc.source().relocated.set(target.to_path_buf(), written);
    }
    log::info!(target: "wavcraft_core::save", "saved {} frames as {} {} to {}", frames, ty.describe(), hooks.plain.map_or(format.name(), Container::describe), target.display());
    Ok(())
}
