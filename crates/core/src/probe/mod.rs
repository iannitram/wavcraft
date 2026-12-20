//! What a file is, from its header alone: format, sample type, rate, channels, length and a
//! title (BWF description or `LIST/INFO INAM` in a WAV, `NAME` in an AIFF, the title tag of
//! anything else). It reads a few kilobytes at the start and at each chunk header, never the
//! audio, and makes no session store; File › Import and the Files panel's metadata columns use
//! it so a file can be listed without being opened.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use soundcraft_audio_io::{FileFormat, SampleFormat};

mod aiff;
mod symphonia;
mod wav;

use aiff::probe_aiff;
use symphonia::probe_symphonia;
use wav::probe_wav;

use crate::io::{OpenError, fixed_str, is_aiff, is_wav};

/// What the header of a file says.
#[derive(Debug, Clone, PartialEq)]
pub struct FileInfo {
    pub format: FileFormat,
    pub sample_format: SampleFormat,
    pub sample_rate: u32,
    pub channels: u16,
    /// Length in frames. For a compressed file whose container does not say, a guess from the
    /// file's size (`estimated`).
    pub frames: u64,
    pub estimated: bool,
    /// The size of the file on disk, in bytes.
    pub file_bytes: u64,
    /// The BWF description or INFO / NAME / tag title; empty when the file has none.
    pub title: String,
}

/// Longest title kept, in bytes.
const TITLE_BYTES: u64 = 256;
const MAX_CHUNKS: usize = 100_000;

fn read_at(file: &mut File, offset: u64, len: u64) -> Result<Vec<u8>, OpenError> {
    file.seek(SeekFrom::Start(offset))?;
    let mut out = Vec::new();
    file.take(len).read_to_end(&mut out)?;
    Ok(out)
}

/// Read the header of `path`. Fails like [`crate::io::open`] does for a file that is not audio
/// or whose header is unusable (a zero rate, no `fmt ` chunk …), so a probe that works is a
/// good sign the open will.
pub fn probe(path: &Path) -> Result<FileInfo, OpenError> {
    let mut file = File::open(path)?;
    let file_bytes = file.metadata()?.len();
    let head = read_at(&mut file, 0, 12)?;
    let ext = path.extension().and_then(|e| e.to_str());
    let (info, title) = if is_wav(&head) {
        probe_wav(&mut file, file_bytes)?
    } else if is_aiff(&head) {
        probe_aiff(&mut file, file_bytes)?
    } else {
        (None, String::new())
    };
    let mut info = match info {
        Some(i) => i,
        None => {
            let detected = if is_wav(&head) {
                FileFormat::Wav
            } else if is_aiff(&head) {
                FileFormat::Aiff
            } else {
                let more = read_at(&mut file, 0, 1 << 12)?;
                soundcraft_audio_io::detect_format(&more, ext)
            };
            let ext = if is_wav(&head) {
                Some("wav")
            } else if is_aiff(&head) {
                Some("aiff")
            } else {
                ext
            };
            let mut i = probe_symphonia(path, file_bytes, ext, detected)?;
            if !title.is_empty() {
                i.title = title.clone();
            }
            i
        }
    };
    info.file_bytes = file_bytes;
    if info.title.is_empty() {
        info.title = title;
    }
    Ok(info)
}

fn clean_title(b: &[u8]) -> String {
    fixed_str(b).chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string()
}

fn pcm_sample_format(bits: u16) -> SampleFormat {
    match bits {
        0..=8 => SampleFormat::Int8,
        9..=16 => SampleFormat::Int16,
        17..=24 => SampleFormat::Int24,
        _ => SampleFormat::Int32,
    }
}
