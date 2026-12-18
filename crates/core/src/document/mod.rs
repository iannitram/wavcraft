//! The open file: the document in the session store, and per-channel waveform peaks.
//!
//! A file is opened by streaming it into the session store ([`crate::io::open`]). Since task 05
//! nothing reads it back whole: the waveform, the spectrogram and the player read frames through
//! [`DocState::read`] in bounded chunks, so memory stays flat however long the file is. What a
//! document keeps in RAM besides the store's block cache is the peaks, about 1/24 of a byte a
//! sample.

mod cache;
mod level;
mod peaks;
mod store_channel;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use soundcraft_audio_io::{AudioBuffer, AudioInfo, FileFormat, SampleFormat};

use crate::doc::span::EditSpan;
use crate::doc::{Channel, DocState, Piece, SourceFormat};
pub use crate::io::OpenError;
use crate::io::OpenOptions;
use crate::store::{BLOCK_FRAMES, BlockId, Store, StoreOptions};

pub use cache::{BLOCK_CACHE_BYTES, PeakBlockCache};
use peaks::PEAK_MIN_SPAN;
pub use peaks::{PEAK_BLOCK, WavePeaks};
pub use store_channel::StoreChannel;

/// A change covering more than this share of the document (its larger side over the new length)
/// rebuilds the overviews in full, one thread per channel, instead of block by block. Past about
/// half, almost every block is new anyway and the per-block walk only adds overhead.
const FULL_BUILD_OVER: (u64, u64) = (1, 2);

/// One audio file open in the session store.
#[derive(Debug, Clone)]
pub struct Document {
    /// Where the file came from (empty for a document made in memory).
    pub path: PathBuf,
    /// What the file said about itself: format, bit depth, rate, channels.
    pub info: AudioInfo,
    /// The document in the session store: the one place the samples live.
    pub state: DocState,
    /// One waveform overview per channel, for drawing at any zoom.
    pub peaks: Vec<WavePeaks>,
    /// How the overviews were made at open (see [`PeakReport`]).
    pub peak_report: PeakReport,
    /// Level-0 summaries of the blocks in this document's history, shared by every step (see
    /// [`PeakBlockCache`]). `after_step` hands the same cache to the new document.
    pub peak_blocks: Arc<Mutex<PeakBlockCache>>,
}

/// How a document's waveform overviews came about, for the status line and scripted checks.
#[derive(Debug, Clone, PartialEq)]
pub struct PeakReport {
    /// `off` (no cache folder, or not opened from a file), `hit` (loaded from the cache), or
    /// `miss`, `stale`, `corrupt` (computed, and saved for next time).
    pub result: &'static str,
    /// Milliseconds spent loading (on a hit) or computing the overviews.
    pub ms: f64,
    /// Why the cache file could not be written, if it could not.
    pub write_error: Option<String>,
    /// For a history step: whether the change was past [`FULL_BUILD_OVER`] and the overviews were
    /// rebuilt in full rather than updated block by block.
    pub full_rebuild: bool,
}

impl PeakReport {
    fn off(ms: f64) -> PeakReport {
        PeakReport { result: "off", ms, write_error: None, full_rebuild: false }
    }
}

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

    /// Show a new history state without rereading unchanged audio. The same piece-table
    /// diff handles edits, undo, redo and arbitrary History panel jumps.
    pub fn after_step(&self, state: DocState) -> Result<Document, OpenError> {
        if state.len_frames() == 0 {
            return Err(OpenError::Empty);
        }
        let started = std::time::Instant::now();
        let span = EditSpan::between(&self.state, &state);
        // A change past half the document touches nearly every block: rebuild in full, which is
        // what open does, instead of walking each block of the span.
        let (num, den) = FULL_BUILD_OVER;
        let full_rebuild = span.inserted.max(span.removed).saturating_mul(den) > state.len_frames().saturating_mul(num);
        let peaks = if full_rebuild {
            Self::build_all(&state, &self.peak_blocks)?
        } else {
            let mut peaks = Vec::with_capacity(state.channel_count());
            for ch in 0..state.channel_count() {
                let previous = self.peaks.get(ch).zip(self.state.channel(ch)).map(|(p, channel)| (p, channel.as_ref(), span));
                peaks.push(WavePeaks::updated(&state, ch, previous, Some(&self.peak_blocks)).map_err(|e| OpenError::Io(e.to_string()))?);
            }
            peaks
        };
        Self::trim_blocks(&state, &self.peak_blocks);
        let src = state.source();
        let info = AudioInfo {
            format: src.format,
            sample_format: src.sample_format,
            sample_rate: state.sample_rate(),
            channels: u16::try_from(state.channel_count()).unwrap_or(u16::MAX),
            frames: state.len_frames(),
            bwf: src.bwf.clone(),
        };
        let peak_report = PeakReport { full_rebuild, ..PeakReport::off(started.elapsed().as_secs_f64() * 1000.0) };
        Ok(Document { path: self.path.clone(), info, state, peaks, peak_report, peak_blocks: Arc::clone(&self.peak_blocks) })
    }

    /// Every channel's overview from scratch, one thread per channel, sharing `cache`.
    fn build_all(state: &DocState, cache: &Mutex<PeakBlockCache>) -> Result<Vec<WavePeaks>, OpenError> {
        let built: Vec<std::io::Result<WavePeaks>> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..state.channel_count()).map(|ch| (ch, s.spawn(move || WavePeaks::build_shared(state, ch, cache)))).collect();
            jobs.into_iter()
                .map(|(ch, job)| job.join().unwrap_or_else(|_| Err(std::io::Error::other(format!("the peaks thread of channel {ch} panicked")))))
                .collect()
        });
        built.into_iter().collect::<Result<Vec<_>, _>>().map_err(|e| OpenError::Io(e.to_string()))
    }

    /// Let go of cached blocks that no step in history still holds (see [`PeakBlockCache::trim`]).
    fn trim_blocks(state: &DocState, cache: &Mutex<PeakBlockCache>) {
        let live: HashSet<BlockId> =
            (0..state.channel_count()).filter_map(|ch| state.channel(ch)).flat_map(|c| c.pieces().iter().map(|p| p.block().id())).collect();
        if let Ok(mut cache) = cache.lock() {
            cache.trim(&live);
        }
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

    /// The whole document as one in-memory buffer: for tests, the bench, and a multitrack clip
    /// (which holds its audio in memory by design). The waveform, the spectrogram and the player
    /// read the store in chunks and never call this.
    pub fn audio_buffer(&self) -> std::io::Result<AudioBuffer> {
        self.state.to_audio_buffer()
    }

    /// Length in frames.
    pub fn frames(&self) -> usize {
        usize::try_from(self.state.len_frames()).unwrap_or(usize::MAX)
    }

    /// Sample rate in Hz (never 0 for an open document).
    pub fn sample_rate(&self) -> u32 {
        self.state.sample_rate()
    }

    /// Number of channels.
    pub fn channels(&self) -> usize {
        self.state.channel_count()
    }

    /// Length in seconds.
    pub fn duration_secs(&self) -> f64 {
        self.state.len_frames() as f64 / f64::from(self.state.sample_rate().max(1))
    }

    /// What was wrong with the file that still opened (a header claiming more data than is
    /// there, an unusual sample size…), for the app to show. Empty for a sound file or a
    /// document made in memory.
    pub fn warnings(&self) -> &[String] {
        self.state.source().warnings.as_slice()
    }

    /// The Properties panel's rows, `(label, value)`: the file's path, format, sample rate,
    /// channels, bit depth, duration and size on disk, then what the file carries (Broadcast Wave
    /// fields when present, and what was wrong with it). Audio made in memory has no path or size.
    pub fn properties(&self) -> Vec<(&'static str, String)> {
        let info = &self.info;
        let on_disk = (!self.path.as_os_str().is_empty()).then(|| std::fs::metadata(&self.path).ok()).flatten();
        let mut rows = vec![
            ("Path", if self.path.as_os_str().is_empty() { "(not saved)".to_string() } else { self.path.display().to_string() }),
            ("Format", format!("{:?}", info.format).to_uppercase()),
            ("Sample rate", format!("{} Hz", self.sample_rate())),
            ("Channels", self.channels().to_string()),
            ("Bit depth", bit_depth_text(info.sample_format).to_string()),
            ("Duration", format!("{} ({} frames)", crate::view::format_time(self.frames(), self.sample_rate()), self.frames())),
            ("Size", on_disk.map_or_else(|| "(no file)".to_string(), |m| format!("{} ({} bytes)", crate::space::format_bytes(m.len()), m.len()))),
        ];
        if let Some(b) = &info.bwf {
            for (label, v) in [
                ("BWF description", &b.description),
                ("BWF originator", &b.originator),
                ("BWF originator reference", &b.originator_reference),
                ("BWF origination date", &b.origination_date),
                ("BWF origination time", &b.origination_time),
            ] {
                if !v.is_empty() {
                    rows.push((label, v.clone()));
                }
            }
            if b.time_reference != 0 {
                rows.push(("BWF time reference", format!("{} samples", b.time_reference)));
            }
        }
        for w in self.warnings() {
            rows.push(("Warning", w.clone()));
        }
        rows
    }

    /// File name for a title bar ("Untitled" for a document made in memory).
    pub fn name(&self) -> String {
        self.path.file_name().map_or_else(|| "Untitled".to_string(), |n| n.to_string_lossy().into_owned())
    }

    /// `(min, max)` per pixel column for drawing channel `ch` over the frame range
    /// `[start, end)`.
    ///
    /// A column of at least [`PEAK_MIN_SPAN`] frames comes from the overview: it contains the
    /// column's own range and is within one [`PEAK_BLOCK`] of it on each side. Narrower columns
    /// (zoomed in) are computed from the samples, read from the store: only the frames on screen,
    /// at most `cols * PEAK_MIN_SPAN + 1` frames per call, so single samples stay visible and
    /// exact.
    pub fn waveform_columns(&self, ch: usize, start: f64, end: f64, cols: usize) -> Vec<(f32, f32)> {
        let silent = || vec![(0.0, 0.0); cols];
        let Some(peaks) = self.peaks.get(ch) else { return silent() };
        if cols == 0 || !start.is_finite() || !end.is_finite() || end <= start {
            return silent();
        }
        let per_col = (end - start) / cols as f64;
        if per_col >= PEAK_MIN_SPAN {
            return peaks.columns(start, end, cols);
        }
        let len = self.frames();
        // Only the frames this view shows are read: at most `cols * PEAK_MIN_SPAN + 1` of them.
        let first_frame = start.max(0.0).floor() as usize;
        let last_frame = (end.ceil().max(0.0) as usize).min(len);
        if first_frame >= last_frame {
            return silent();
        }
        let mut samples = vec![0.0f32; last_frame - first_frame];
        match self.state.read(ch, first_frame as u64, &mut samples) {
            Ok(n) => samples.truncate(n),
            Err(e) => {
                log::warn!(target: "wavcraft", "reading the waveform from the store failed: {e}");
                return silent();
            }
        }
        (0..cols)
            .map(|c| {
                let a = start + c as f64 * per_col;
                let b = a + per_col;
                if b <= 0.0 || a >= len as f64 {
                    return (0.0, 0.0);
                }
                let first = a.max(0.0).floor() as usize;
                let last = (b.ceil() as usize).clamp(first + 1, len);
                let span = samples.get(first.saturating_sub(first_frame)..last.saturating_sub(first_frame)).unwrap_or(&[]);
                let folded = span.iter().filter(|v| v.is_finite()).fold((f32::INFINITY, f32::NEG_INFINITY), |m, v| (m.0.min(*v), m.1.max(*v)));
                if folded.0 > folded.1 { (0.0, 0.0) } else { folded }
            })
            .collect()
    }
}

/// The bit depth as the Properties panel says it.
fn bit_depth_text(f: SampleFormat) -> &'static str {
    match f {
        SampleFormat::Int8 => "8-bit integer",
        SampleFormat::Int16 => "16-bit integer",
        SampleFormat::Int24 => "24-bit integer",
        SampleFormat::Int32 => "32-bit integer",
        SampleFormat::Float32 => "32-bit float",
        SampleFormat::Float64 => "64-bit float",
        SampleFormat::Compressed => "compressed (no fixed depth)",
    }
}
