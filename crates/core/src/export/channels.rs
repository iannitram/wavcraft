use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::doc::DocState;
use crate::save::{Slice, save_slice};

use super::naming::{channel_suffix, expand_pattern, free_path};
use super::{ExportError, ExportOptions, make_folder};

/// Default pattern for extracted channels: `<name>_L`.
pub const DEFAULT_CHANNEL_PATTERN: &str = "{name}_{channel}";

/// Write each channel of `doc` as its own mono WAV in `folder`, named by `opts.pattern` (default
/// [`DEFAULT_CHANNEL_PATTERN`], with `{base}` and `{name}` both the document's name). The
/// document's markers go into each file. `progress` gets 0 to 1 over the whole batch.
/// Returns the files, in channel order.
pub fn extract_channels(
    doc: &DocState,
    folder: &Path,
    base: &str,
    opts: &ExportOptions,
    progress: &mut dyn FnMut(f64),
) -> Result<Vec<PathBuf>, ExportError> {
    let count = doc.channel_count();
    if count < 2 {
        return Err(ExportError::Nothing("the file has one channel already; there is nothing to extract".to_string()));
    }
    if doc.len_frames() == 0 {
        return Err(ExportError::Nothing("the file has no audio".to_string()));
    }
    make_folder(folder)?;
    let markers = doc.markers().to_wav_chunks();
    let (mut taken, mut written) = (HashSet::new(), Vec::new());
    for ch in 0..count {
        let stem = expand_pattern(&opts.pattern, base, ch + 1, &channel_suffix(ch, count), base);
        let path = free_path(folder, &stem, &mut taken);
        let slice = Slice { channels: vec![ch], range: 0..doc.len_frames(), markers: markers.clone() };
        let mut report = |p: f64| progress((ch as f64 + p) / count as f64);
        if let Err(error) = save_slice(doc, &slice, &path, opts.ty, &mut report, opts.fail_after) {
            return Err(ExportError::Save { path, error, written });
        }
        written.push(path);
    }
    Ok(written)
}
