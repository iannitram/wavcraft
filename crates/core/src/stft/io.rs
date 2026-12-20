//! Zero-padded document read helper for STFT chunked streaming.

use std::io;

use crate::doc::DocState;

/// `len` frames of channel `channel` starting at document frame `from` (which may be negative);
/// frames before the start or past the end of the document read as silence. A run uses it to
/// fetch the audio around a chunk.
pub fn read_padded(doc: &DocState, channel: usize, from: i64, len: usize) -> io::Result<Vec<f32>> {
    let mut out = vec![0.0f32; len];
    let doc_len = i64::try_from(doc.len_frames()).unwrap_or(i64::MAX);
    let (a, b) = (from.max(0), (from + len as i64).min(doc_len));
    if a < b {
        let dst = &mut out[(a - from) as usize..(b - from) as usize];
        let got = doc.read(channel, a as u64, dst)?;
        if got != dst.len() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length"));
        }
    }
    Ok(out)
}
