use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::doc::DocState;
use crate::markers::Marker;
use crate::save::{Slice, save_slice};

use super::naming::{expand_pattern, free_path};
use super::{ExportError, ExportOptions, make_folder};

/// Default pattern for exported ranges: the marker's name.
pub const DEFAULT_RANGE_PATTERN: &str = "{name}";

/// The range markers an export covers: ranges only (a point has no audio), clipped to the
/// document, empty ones dropped; `only` limits it to those ids.
pub fn exportable_ranges<'a>(doc: &'a DocState, only: Option<&[u64]>) -> Vec<(&'a Marker, Range<u64>)> {
    let len = doc.len_frames();
    doc.markers()
        .iter()
        .filter(|m| !m.is_point() && only.is_none_or(|ids| ids.contains(&m.id)))
        .filter_map(|m| {
            let r = m.start.min(len)..m.end.min(len);
            (r.end > r.start).then_some((m, r))
        })
        .collect()
}

/// Write each range marker (see [`exportable_ranges`]) as its own WAV of all channels in
/// `folder`, named by `opts.pattern` (default [`DEFAULT_RANGE_PATTERN`]; `{index}` counts the
/// ranges in order from 1). Ranges may overlap. Returns the files in marker order.
pub fn export_ranges(
    doc: &DocState,
    folder: &Path,
    only: Option<&[u64]>,
    base: &str,
    opts: &ExportOptions,
    progress: &mut dyn FnMut(f64),
) -> Result<Vec<PathBuf>, ExportError> {
    let ranges = exportable_ranges(doc, only);
    if ranges.is_empty() {
        return Err(ExportError::Nothing("there are no range markers to export".to_string()));
    }
    make_folder(folder)?;
    let (mut taken, mut written) = (HashSet::new(), Vec::new());
    let all: Vec<usize> = (0..doc.channel_count()).collect();
    for (i, (m, range)) in ranges.iter().enumerate() {
        let stem = expand_pattern(&opts.pattern, &m.name, i + 1, "", base);
        let path = free_path(folder, &stem, &mut taken);
        let slice = Slice { channels: all.clone(), range: range.clone(), markers: Vec::new() };
        let mut report = |p: f64| progress((i as f64 + p) / ranges.len() as f64);
        if let Err(error) = save_slice(doc, &slice, &path, opts.ty, &mut report, opts.fail_after) {
            return Err(ExportError::Save { path, error, written });
        }
        written.push(path);
    }
    Ok(written)
}
