//! The tags of a FLAC or AIFF source that a save in the same format copies through: found by
//! walking the file's block or chunk headers again, and streamed, never held whole.

mod aiff;
mod flac;

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::doc::DocState;

pub(super) use flac::COMMENTS as FLAC_COMMENTS;

/// The most blocks or chunks looked at in one file.
const MAX_ENTRIES: usize = 100_000;

/// One stretch of the source file to copy, with the header to write before it.
struct Span {
    /// The block type of a FLAC block; 0 for an AIFF chunk.
    kind: u8,
    head: Vec<u8>,
    offset: u64,
    len: u64,
    /// A zero byte follows (an AIFF chunk of odd length).
    pad: bool,
}

/// The tags to copy from an open source file; never empty.
pub(super) struct Kept {
    file: File,
    spans: Vec<Span>,
}

impl Kept {
    /// How many bytes [`Kept::copy_to`] writes.
    pub(super) fn len(&self) -> u64 {
        self.spans.iter().map(|s| s.head.len() as u64 + s.len + u64::from(s.pad)).sum()
    }

    /// Whether a FLAC block of type `kind` is among them.
    pub(super) fn has(&self, kind: u8) -> bool {
        self.spans.iter().any(|s| s.kind == kind)
    }

    /// Write every header and its bytes to `out`. Fails if the source file got shorter.
    pub(super) fn copy_to(&mut self, out: &mut impl Write) -> io::Result<()> {
        for s in &self.spans {
            out.write_all(&s.head)?;
            self.file.seek(SeekFrom::Start(s.offset))?;
            if io::copy(&mut (&self.file).take(s.len), out)? != s.len {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the source file's tags changed while saving"));
            }
            if s.pad {
                out.write_all(&[0])?;
            }
        }
        Ok(())
    }
}

/// The file `doc`'s tags are in now: the one last saved in the source's format, else the one opened.
fn tagged_files(doc: &DocState) -> Vec<PathBuf> {
    let src = doc.source();
    src.relocated.get().map(|(path, _)| path).into_iter().chain([src.path.clone()]).filter(|p| !p.as_os_str().is_empty()).collect()
}

/// The first of `doc`'s files that `find` can read, with the tags it finds there; `None` when
/// there are none.
fn kept(doc: &DocState, find: fn(&mut File, u64) -> io::Result<Vec<Span>>) -> Option<Kept> {
    let open = |path: &Path| -> io::Result<Kept> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        let spans = find(&mut file, len)?;
        Ok(Kept { file, spans })
    };
    for path in tagged_files(doc) {
        match open(&path) {
            Ok(k) => return (!k.spans.is_empty()).then_some(k),
            Err(e) => log::warn!(target: "wavcraft_core::save", "the tags of the source file could not be read: {e}"),
        }
    }
    None
}

/// The `N` bytes at `at`, or `None` past the end of the file.
fn read_at<const N: usize>(file: &mut File, at: u64) -> io::Result<Option<[u8; N]>> {
    file.seek(SeekFrom::Start(at))?;
    let mut out = [0u8; N];
    match file.read_exact(&mut out) {
        Ok(()) => Ok(Some(out)),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
        Err(e) => Err(e),
    }
}

/// The comment and picture blocks of `doc`'s source, when that is a FLAC file; the last of them
/// is marked as the last metadata block.
pub(super) fn flac_blocks(doc: &DocState) -> Option<Kept> {
    (doc.source().format == soundcraft_audio_io::FileFormat::Flac).then(|| kept(doc, flac::find)).flatten()
}

/// The text, ID3 and XMP chunks of `doc`'s source, when that is an AIFF file.
pub(super) fn aiff_chunks(doc: &DocState) -> Option<Kept> {
    (doc.source().format == soundcraft_audio_io::FileFormat::Aiff).then(|| kept(doc, aiff::find)).flatten()
}
