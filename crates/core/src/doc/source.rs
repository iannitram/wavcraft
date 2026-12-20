use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use soundcraft_audio_io::{BwfInfo, FileFormat, SampleFormat};

use crate::meta::Metadata;
use crate::store::BlockId;

/// A chunk of the source file (WAV/AIFF): its id, where its header starts, its declared size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkInfo {
    pub id: [u8; 4],
    /// Byte offset of the chunk's 8-byte header in the file.
    pub offset: u64,
    /// The size its header declares (the body may be shorter in a truncated file).
    pub size: u64,
}

impl ChunkInfo {
    pub fn id_str(&self) -> String {
        String::from_utf8_lossy(&self.id).into_owned()
    }
}

/// Chunks the opener reads (WAV `fmt `/`data`/`ds64`/`bext`, AIFF `COMM`/`SSND`/`FVER`) or
/// that are only padding.
const UNDERSTOOD: [&[u8; 4]; 8] = [b"fmt ", b"data", b"ds64", b"bext", b"COMM", b"SSND", b"FVER", b"JUNK"];
/// Chunks that hold markers or loop points (task 08 reads them).
const MARKERS: [&[u8; 4]; 6] = [b"cue ", b"LIST", b"smpl", b"MARK", b"INST", b"COMT"];

/// What the opened file was, and anything about it a save (task 06) or markers (task 08) need.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceFormat {
    pub path: PathBuf,
    pub format: FileFormat,
    pub sample_format: SampleFormat,
    pub sample_rate: u32,
    pub channels: u16,
    /// The speaker mask of a WAV `WAVE_FORMAT_EXTENSIBLE` header (bit 0 front left, 1 front
    /// right, 2 centre, 3 LFE…), when the file has one.
    pub channel_mask: Option<u32>,
    /// The WAV header was RF64 / BW64.
    pub rf64: bool,
    pub bwf: Option<BwfInfo>,
    /// Every chunk of a WAV or AIFF file, in file order (empty for other formats).
    pub chunks: Vec<ChunkInfo>,
    /// What was wrong with the file but still opened: truncation, damaged packets.
    pub warnings: Vec<String>,
    /// The `bext` and `LIST`/`INFO` metadata, as read and as edited (one undo step per edit).
    pub meta: Metadata,
    /// Where each block of the opened file's first channel started, in frames, for the BWF
    /// time reference: a save moves it by how far the document's start moved.
    pub origin: Arc<Vec<(BlockId, u64)>>,
    /// Where the chunks to copy through live now, after a save has rewritten the file.
    pub relocated: Relocated,
    /// Dither and noise shaping a save applies when it reduces the depth (off unless Convert
    /// Sample Type turned it on).
    pub dither: crate::dither::DitherSettings,
}

/// The file the save copies unknown chunks from, when a save has replaced the opened one: its
/// path and its chunks. Shared by every state of one open document (a save changes the file
/// on disk, not one step of the history).
#[derive(Debug, Clone, Default)]
pub struct Relocated(Arc<Mutex<Option<RelocatedFile>>>);

type RelocatedFile = (PathBuf, Vec<ChunkInfo>);

impl Relocated {
    pub fn get(&self) -> Option<RelocatedFile> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set(&self, path: PathBuf, chunks: Vec<ChunkInfo>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some((path, chunks));
    }
}

impl PartialEq for Relocated {
    fn eq(&self, other: &Relocated) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.get() == other.get()
    }
}

impl SourceFormat {
    /// A source for audio made in memory (tests, new files).
    pub fn synthetic(sample_rate: u32, channels: u16) -> SourceFormat {
        SourceFormat {
            path: PathBuf::new(),
            format: FileFormat::Wav,
            sample_format: SampleFormat::Float32,
            sample_rate,
            channels,
            channel_mask: None,
            rf64: false,
            bwf: None,
            chunks: Vec::new(),
            warnings: Vec::new(),
            meta: Metadata::default(),
            origin: Arc::new(Vec::new()),
            relocated: Relocated::default(),
            dither: crate::dither::DitherSettings::default(),
        }
    }

    /// Chunks the opener skipped without reading (what a save would drop).
    pub fn skipped_chunks(&self) -> Vec<&ChunkInfo> {
        self.chunks.iter().filter(|c| !UNDERSTOOD.contains(&&c.id)).collect()
    }

    /// Chunks that hold markers (`cue `, `LIST`, `smpl`, AIFF `MARK`, …), for task 08.
    pub fn marker_chunks(&self) -> Vec<&ChunkInfo> {
        self.chunks.iter().filter(|c| MARKERS.contains(&&c.id)).collect()
    }
}
