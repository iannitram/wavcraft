//! WAV cue and `LIST`/`adtl` marker reader.

use crate::doc::{ChunkInfo, SourceFormat};
use crate::io::Job;
use crate::markers::Markers;

/// The markers a WAV file carries (A183): its `cue ` chunk and `LIST`/`adtl` chunks. A file
/// without them, or with damaged ones, gives none; the audio opens either way.
pub(in crate::io) fn read_wav_markers(job: &mut Job<'_>, src: &SourceFormat, frames: u64) -> Markers {
    const MAX_CHUNK: u64 = 16 << 20;
    let file_len = job.file_len;
    let fits = |c: &&ChunkInfo| c.size <= MAX_CHUNK && c.offset.saturating_add(8).saturating_add(c.size) <= file_len;
    let wanted: Vec<(ChunkInfo, bool)> =
        src.chunks.iter().filter(|c| &c.id == b"cue " || &c.id == b"LIST").filter(fits).map(|c| (c.clone(), &c.id == b"cue ")).collect();
    let mut cue = Vec::new();
    let mut lists = Vec::new();
    for (c, is_cue) in wanted {
        let Ok(body) = job.read_at(c.offset + 8, c.size) else { continue };
        if is_cue && cue.is_empty() {
            cue = body;
        } else if !is_cue {
            lists.push(body);
        }
    }
    let lists: Vec<&[u8]> = lists.iter().map(Vec::as_slice).collect();
    Markers::from_wav_chunks(&cue, &lists, frames)
}
