//! Opening and constructing [`Document`] instances from files, streams, or memory.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use soundcraft_audio_io::{AudioBuffer, AudioInfo, FileFormat, SampleFormat};

use super::{Document, OpenError, PeakBlockCache, PeakReport};
use crate::doc::{Channel, DocState, Piece, SourceFormat};
use crate::io::OpenOptions;
use crate::store::{BLOCK_FRAMES, Store, StoreOptions};

impl Document {
    /// Stream `path` into a new session store.
    pub fn open(path: &Path) -> Result<Document, OpenError> {
        Document::open_with(path, &mut |_| {}, &AtomicBool::new(false))
    }

    /// [`open`](Self::open) with progress (0 to 1, for the streaming part) and a cancel flag.
    pub fn open_with(path: &Path, progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> Result<Document, OpenError> {
        Document::open_in(path, &OpenOptions::default(), progress, cancel)
    }

    /// [`open_with`](Self::open_with) with the session folder and store set by `opts`.
    pub fn open_in(path: &Path, opts: &OpenOptions, progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> Result<Document, OpenError> {
        // The key is taken before the file is read, so a file changed while it opens is stale next time.
        let key = opts.peak_cache.as_ref().and_then(|dir| Some((dir, crate::peakcache::Key::of_file(path).ok()?)));
        let state = crate::io::open(path, opts, progress, cancel)?;
        Document::from_state_cached(path.to_path_buf(), state, key.as_ref().map(|(d, k)| (d.as_path(), k)))
    }

    /// File > Import > Raw Data: [`open_in`](Self::open_in) for a headerless file described by `spec`.
    pub fn open_raw_in(
        path: &Path,
        spec: &crate::io::RawSpec,
        opts: &OpenOptions,
        progress: &mut dyn FnMut(f64),
        cancel: &AtomicBool,
    ) -> Result<Document, OpenError> {
        let state = crate::io::open_raw(path, spec, opts, progress, cancel)?;
        Document::from_state(path.to_path_buf(), state)
    }

    /// Fully build a document without a previous overview, reading the store in bounded
    /// chunks, one thread per channel. Use [`after_step`](Self::after_step) for history changes.
    pub fn from_state(path: PathBuf, state: DocState) -> Result<Document, OpenError> {
        Document::from_state_cached(path, state, None)
    }

    /// [`from_state`](Self::from_state) with a peak cache (folder and key): the overviews are
    /// loaded from it when it holds them for this version of the file, otherwise computed and saved.
    pub fn from_state_cached(path: PathBuf, state: DocState, cache: Option<(&Path, &crate::peakcache::Key)>) -> Result<Document, OpenError> {
        if state.len_frames() == 0 || state.sample_rate() == 0 {
            return Err(OpenError::Empty);
        }
        let src = state.source();
        let info = AudioInfo {
            format: src.format,
            sample_format: src.sample_format,
            sample_rate: state.sample_rate(),
            channels: u16::try_from(state.channel_count()).unwrap_or(u16::MAX),
            frames: state.len_frames(),
            bwf: src.bwf.clone(),
        };
        let frames = state.len_frames();
        let channels = state.channel_count();
        let started = std::time::Instant::now();
        let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1000.0;
        let mut report = PeakReport::off(0.0);
        let peak_blocks = Arc::new(Mutex::new(PeakBlockCache::default()));
        let mut cached = None;
        if let Some((dir, key)) = cache {
            match crate::peakcache::load(dir, key, channels, frames) {
                Ok(peaks) => {
                    report = PeakReport { result: "hit", ms: ms(started), write_error: None, full_rebuild: false };
                    cached = Some(peaks);
                }
                Err(miss) => report.result = miss.word(),
            }
        }
        let peaks = match cached {
            Some(peaks) => peaks,
            None => {
                let t = std::time::Instant::now();
                let built = Self::build_all(&state, &peak_blocks)?;
                report.ms = ms(t);
                if let Some((dir, key)) = cache {
                    report.write_error =
                        crate::peakcache::store(dir, key, frames, &built, crate::peakcache::DEFAULT_CAP_BYTES).err().map(|e| e.to_string());
                }
                built
            }
        };
        Ok(Document { path, info, state, peaks, peak_report: report, peak_blocks })
    }

    /// Decode a file already in memory into a new session store. `path` supplies the extension
    /// hint and the display name.
    pub fn from_bytes(path: &Path, bytes: &[u8]) -> Result<Document, OpenError> {
        let ext = path.extension().and_then(|e| e.to_str());
        let (info, audio) = soundcraft_audio_io::decode(bytes, ext).map_err(|e| OpenError::Decode(e.to_string()))?;
        Document::from_audio(path.to_path_buf(), info, &audio)
    }

    /// Wrap audio that is already decoded (new files, tests): it is written into a session store
    /// under the system temp folder.
    pub fn from_buffer(audio: AudioBuffer) -> Result<Document, OpenError> {
        let info = AudioInfo {
            format: FileFormat::Wav,
            sample_format: SampleFormat::Float32,
            sample_rate: audio.sample_rate,
            channels: u16::try_from(audio.num_channels()).unwrap_or(u16::MAX),
            frames: audio.frames() as u64,
            bwf: None,
        };
        Document::from_audio(PathBuf::new(), info, &audio)
    }

    /// Build a document by streaming an in-memory `AudioBuffer` into a temp session store.
    fn from_audio(path: PathBuf, info: AudioInfo, audio: &AudioBuffer) -> Result<Document, OpenError> {
        if audio.frames() == 0 || audio.sample_rate == 0 {
            return Err(OpenError::Empty);
        }
        let io = |e: std::io::Error| OpenError::Io(e.to_string());
        let root = std::env::temp_dir().join("wavcraft-memory-sessions");
        let store = Store::create_session(Some(&root), StoreOptions::default()).map_err(io)?;
        let mut channels = Vec::with_capacity(audio.channels.len());
        for samples in &audio.channels {
            let mut channel = Channel::new();
            for chunk in samples.chunks(BLOCK_FRAMES) {
                let block = store.append(chunk).map_err(io)?;
                channel.push(Piece::whole(block).ok_or_else(|| OpenError::Io("empty block".to_string()))?);
            }
            channels.push(channel);
        }
        let channel_count = u16::try_from(channels.len()).unwrap_or(u16::MAX);
        let mut source = SourceFormat::synthetic(audio.sample_rate, channel_count);
        source.format = info.format;
        source.sample_format = info.sample_format;
        let state = DocState::new(store, channels, audio.sample_rate, source).map_err(|e| OpenError::Io(e.to_string()))?;
        Document::from_state(path, state)
    }
}
