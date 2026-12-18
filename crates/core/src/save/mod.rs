//! Save (task 06): WAV, AIFF, FLAC, Ogg Vorbis (f93) and MP3 (A3.4, through [`save_mp3`]), and Sony Wave64, Apple CAF and Sun/NeXT AU (f91). The document is streamed out 64 K frames at a time with
//! [`DocState::read`], never flattened, so a three-hour file saves on an 8 GB machine. Integer
//! samples are `round(x · 2^(bits−1))`, clamped (dither and noise shaping, [`crate::dither`], only
//! when the document's `SourceFormat::dither` asks for them, A163): the exact inverse of how they
//! are read, so untouched audio saves bit for bit. Above 4 GiB a WAV is RF64; AIFF (32-bit sizes)
//! is refused there.
//!
//! **A save never damages the target:** it writes a temporary file in the same folder, syncs it,
//! and renames it over the target only when it is complete. Any failure removes that temporary
//! file and leaves the target as it was.
//!
//! **The temporary file is the save's own** (Codex review CX-W2/W6, 2026-10-19): a new name each
//! time, `.<name>.wavcraft-tmp-<16 random hex>`, made with exclusive create (never an existing
//! file, never through a link), locked and kept open while it is written, and removed only by
//! the save that made it. One left by a save that was killed (unlocked, untouched for a minute)
//! is removed by the next save of the same file; one whose save is still running stays.
//!
//! **WAV keeps the source's chunks** (Roadmap A272, A265, A256): only a whole-document WAV save
//! copies the source's chunks through and records where they landed. AIFF, FLAC and Ogg Vorbis are
//! written from the samples alone (Vorbis is lossy: the sample type is ignored there).

mod chunks;
mod estimate;
mod formats;
mod headers;
mod mp3;
mod vorbis;

use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use craft_audio::flac::{Encoder as FlacEncoder, EncoderConfig as FlacEncoderConfig, STREAMINFO_OFFSET};

use crate::dither::{DitherSettings, Ditherer};
use crate::doc::{ChunkInfo, DocState};
use crate::mp3_options::{Mp3Options, mp3_check};
use crate::store::BLOCK_FRAMES;

use self::chunks::{Item, plan_chunks, plan_extra};
use self::headers::{write_aiff_header, write_au_header, write_caf_header, write_w64_header};
use self::mp3::write_mp3_stream;
use self::vorbis::write_vorbis_stream;

pub use self::estimate::{SizeEstimate, estimate_mp3_size, estimate_size};
pub use self::formats::{
    AiffKind, ApplyFn, Container, ExtraChunk, FileKind, Part, SampleType, SaveError, SaveFormat, SaveOptions, Slice, Transform,
    VORBIS_DEFAULT_QUALITY, VORBIS_QUALITY_RANGE,
};
pub(crate) use self::headers::{W64_DATA, W64_FMT, W64_RIFF, W64_WAVE, WavHeaderSpec, write_header};

/// The fixed temporary name saves used before the Codex review (`<name>.wavcraft-tmp`). Saves no
/// longer write or remove it: a file there may be another program's (CX-W2).
pub fn temp_path(target: &Path) -> PathBuf {
    let name = target.file_name().map_or_else(|| "untitled".into(), |n| n.to_string_lossy().into_owned());
    target.with_file_name(format!("{name}.wavcraft-tmp"))
}

/// The start of every temporary file name a save of `target` uses.
fn temp_prefix(target: &Path) -> String {
    let name = target.file_name().map_or_else(|| "untitled".into(), |n| n.to_string_lossy().into_owned());
    format!(".{name}.wavcraft-tmp-")
}

/// The temporary files of saves of `target` now beside it (running, or left by a kill).
pub fn temp_files(target: &Path) -> Vec<PathBuf> {
    let (dir, prefix) = (target.parent().unwrap_or(Path::new(".")), temp_prefix(target));
    let Ok(entries) = std::fs::read_dir(if dir.as_os_str().is_empty() { Path::new(".") } else { dir }) else { return Vec::new() };
    entries.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&prefix)).map(|e| e.path()).collect()
}

/// A leftover is removed only when nothing has written it for this long, as well as unlocked.
pub const LEFTOVER_AGE: Duration = Duration::from_secs(60);

/// A save's own temporary file: a fresh name, exclusive create, locked while it is written.
struct TempFile {
    path: PathBuf,
    file: File,
}

impl TempFile {
    fn create(target: &Path, owner_only: bool) -> io::Result<TempFile> {
        let prefix = temp_prefix(target);
        for _ in 0..16 {
            let path = target.with_file_name(format!("{prefix}{}", crate::random::hex(8)?));
            // create_new: O_CREAT|O_EXCL, which also refuses a link at that name.
            let mut opts = OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            if owner_only {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            #[cfg(not(unix))]
            let _ = owner_only; // Windows: the file inherits its folder's access list
            match opts.open(&path) {
                Ok(file) => {
                    file.try_lock().map_err(|e| io::Error::other(format!("could not lock the temporary file: {e}")))?;
                    return Ok(TempFile { path, file });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free name for the temporary file"))
    }
}

/// Remove the temporary files that saves of `target` left when they were killed: unlocked (the
/// system drops a dead program's locks) and untouched for [`LEFTOVER_AGE`]. Anything uncertain
/// (a link, locked, recent, unreadable) stays. Returns how many went.
pub fn remove_leftover_temps(target: &Path) -> usize {
    let mut removed = 0;
    for path in temp_files(target) {
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        let old = meta.modified().ok().and_then(|m| SystemTime::now().duration_since(m).ok()).is_some_and(|age| age >= LEFTOVER_AGE);
        if !meta.is_file() || !old {
            continue;
        }
        let Ok(file) = OpenOptions::new().read(true).write(true).open(&path) else { continue };
        if file.try_lock().is_err() {
            continue; // a save is still writing it
        }
        // Holding the lock, so no save can be using it; on Windows the handle must close first.
        drop(file);
        if std::fs::remove_file(&path).is_ok() {
            removed += 1;
            log::warn!(target: "wavcraft_core::save", "decision: removed a temporary file left by a save that was stopped: {}", path.display());
        }
    }
    removed
}

/// How one save runs. `fail_after` stops with an I/O error after some frames (tests: a save that
/// dies halfway must leave the target whole); `rf64_over` is the RIFF size above which a WAV
/// becomes RF64 (4 GiB; tests lower it); `aiff` is the AIFF kind; `relocate` records where the
/// source's chunks landed, which only a whole-document WAV save may do; `quality` is the Ogg
/// Vorbis VBR quality (-1 to 10).
#[derive(Clone, Copy)]
pub(super) struct Hooks<'a> {
    pub(super) fail_after: Option<u64>,
    pub(super) rf64_over: u64,
    pub(super) aiff: AiffKind,
    pub(super) relocate: bool,
    pub(super) quality: f32,
    /// The Wave64, CAF or AU layout to write instead of `format` (`None`: `format` as it is).
    pub(super) plain: Option<Container>,
    /// Whether the save writes the metadata (A262): off, the file holds only the format chunks and `data`,
    /// and no chunk of the source is copied.
    pub(super) metadata: bool,
    /// The chunks written after `data` when `metadata` is set.
    pub(super) extra: &'a [ExtraChunk],
    /// Whether a whole-document WAV save copies the source's chunks and the document's markers
    /// (`plan_chunks`). Off for a [`Slice`]: its file holds only `data` and the slice's own chunks.
    pub(super) source_chunks: bool,
    /// Set from another thread to stop the save (A263).
    pub(super) cancel: Option<&'a AtomicBool>,
    /// Test only: wait this long after each 64 K-frame block.
    pub(super) block_delay: Duration,
    /// The batch runner's per-chunk change (`None` for every other save): the samples written are
    /// the transform's `channels`, not the document's.
    pub(super) transform: Option<&'a RefCell<Transform<'a>>>,
    /// MP3 only (A3.4): the bitrate and mono choices; the defaults for every other format.
    pub(super) mp3: Mp3Options,
    /// The Save As dither choice (A4.4), already resolved with [`save_dither_for`]; `None`: the document's own.
    pub(super) dither: Option<DitherSettings>,
}

pub(super) fn no_hooks<'a>() -> Hooks<'a> {
    Hooks {
        fail_after: None,
        rf64_over: u32::MAX as u64,
        aiff: AiffKind::Aiff,
        relocate: true,
        quality: VORBIS_DEFAULT_QUALITY,
        plain: None,
        metadata: true,
        extra: &[],
        source_chunks: true,
        cancel: None,
        block_delay: Duration::ZERO,
        transform: None,
        mp3: Mp3Options::default(),
        dither: None,
    }
}

/// [`save_wav`] with options: metadata on or off, cancel, and the test delay.
pub fn save_wav_with(doc: &DocState, target: &Path, ty: SampleType, opts: &SaveOptions, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    let hooks = Hooks {
        metadata: opts.include_metadata,
        extra: &opts.extra_chunks,
        cancel: opts.cancel,
        block_delay: opts.block_delay,
        dither: opts.dither.map(|d| save_dither_for(doc, ty, d)),
        ..no_hooks()
    };
    save_inner(doc, target, SaveFormat::Wav, ty, &Part::whole(doc), progress, hooks)
}

/// Save `doc` to `target` as a WAV file of `ty` samples, replacing it atomically.
/// `progress` gets 0 to 1 as the samples go out.
pub fn save_wav(doc: &DocState, target: &Path, ty: SampleType, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    save_inner(doc, target, SaveFormat::Wav, ty, &Part::whole(doc), progress, no_hooks())
}

/// [`save_wav`] for a [`Slice`] of `doc`: the same temporary file, sync and atomic rename, and a
/// failure leaves no temporary file and the target as it was. The slice's chunks go after the
/// audio, and nothing is recorded for a later copy (the file is not the document's).
pub fn save_slice(
    doc: &DocState,
    slice: &Slice,
    target: &Path,
    ty: SampleType,
    progress: &mut dyn FnMut(f64),
    fail_after: Option<u64>,
) -> Result<(), SaveError> {
    let part = Part { frames: slice.range.clone(), channels: slice.channels.clone() };
    let extra = split_chunks(&slice.markers);
    let hooks = Hooks { fail_after, relocate: false, extra: &extra, source_chunks: false, ..no_hooks() };
    save_inner(doc, target, SaveFormat::Wav, ty, &part, progress, hooks)
}

/// The chunks of a headed chunk list (`id`, little-endian size, body, pad byte when odd); the
/// pad is left out, because the writer adds it.
fn split_chunks(mut bytes: &[u8]) -> Vec<ExtraChunk> {
    let mut out = Vec::new();
    while bytes.len() >= 8 {
        let id = [bytes[0], bytes[1], bytes[2], bytes[3]];
        let size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        let end = (8 + size).min(bytes.len());
        out.push(ExtraChunk { id, data: bytes[8..end].to_vec() });
        let next = (end + (size & 1)).min(bytes.len());
        bytes = &bytes[next..];
    }
    out
}

/// [`save_wav`] with a [`Transform`] applied to every chunk as it goes out; still streamed, so the
/// document is never held whole. No metadata is written: the transform changes the channels, so
/// the source's chunks would not describe the file.
pub fn save_wav_transformed(
    doc: &DocState,
    target: &Path,
    ty: SampleType,
    transform: Transform<'_>,
    progress: &mut dyn FnMut(f64),
) -> Result<(), SaveError> {
    // The callback is reborrowed for this save alone: its object lifetime is then the save's own.
    let Transform { channels, apply } = transform;
    let cell = RefCell::new(Transform { channels, apply: &mut *apply });
    let hooks = Hooks { metadata: false, transform: Some(&cell), ..no_hooks() };
    save_inner(doc, target, SaveFormat::Wav, ty, &Part::whole(doc), progress, hooks)
}

/// Save `doc` to `target` in `format` with `ty` samples, replacing it atomically. A failure of
/// any kind removes this save's temporary file and leaves `target` as it was.
pub fn save(doc: &DocState, target: &Path, format: SaveFormat, ty: SampleType, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    save_inner(doc, target, format, ty, &Part::whole(doc), progress, no_hooks())
}

/// Save `doc` to `target` as MP3 (A3.4, A3.13) with `options`: the bitrate, and mono (a stereo
/// document is mixed down to (L+R)/2 as one channel, A3.5). Encoded frames stream directly to the
/// atomic temporary file with O(1) heap memory, patching the Info tag at offset 0 on completion;
/// non-MP3 sample rates are resampled block by block at high quality. More than two channels or
/// an invalid bitrate are refused with [`SaveError::Unsupported`] before any file is made.
pub fn save_mp3(doc: &DocState, target: &Path, options: Mp3Options, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    save_inner(doc, target, SaveFormat::Mp3, SampleType::Float32, &Part::whole(doc), progress, Hooks { mp3: options, ..no_hooks() })
}

/// [`save_wav`] for any [`Container`]: the same atomic temporary-file-and-rename, the same streaming.
pub fn save_as(doc: &DocState, target: &Path, container: Container, ty: SampleType, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    let hooks = match container {
        Container::Wav => no_hooks(),
        plain => Hooks { plain: Some(plain), relocate: false, ..no_hooks() },
    };
    save_inner(doc, target, SaveFormat::Wav, ty, &Part::whole(doc), progress, hooks)
}

/// Save `doc` to `target` as Ogg Vorbis at VBR `quality` (-1 to 10; outside that is refused),
/// streamed and replaced atomically like every save.
pub fn save_vorbis(doc: &DocState, target: &Path, quality: f32, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    let (lo, hi) = VORBIS_QUALITY_RANGE;
    if !(lo..=hi).contains(&quality) {
        return Err(SaveError::Unsupported(format!("Vorbis quality is {lo} to {hi}, not {quality}")));
    }
    save_inner(doc, target, SaveFormat::Vorbis, SampleType::Float32, &Part::whole(doc), progress, Hooks { quality, ..no_hooks() })
}

/// [`save`] with the AIFF kind chosen (ignored for WAV and FLAC).
pub fn save_aiff_kind(
    doc: &DocState,
    target: &Path,
    format: SaveFormat,
    ty: SampleType,
    aiff: AiffKind,
    progress: &mut dyn FnMut(f64),
) -> Result<(), SaveError> {
    save_inner(doc, target, format, ty, &Part::whole(doc), progress, Hooks { aiff, ..no_hooks() })
}

/// How many bits of precision a sample type holds, for comparing depths.
fn depth_rank(ty: SampleType) -> u32 {
    match ty {
        SampleType::Int16 => 16,
        SampleType::Int24 => 24,
        SampleType::Int32 => 32,
        SampleType::Float32 | SampleType::Float64 => 64,
    }
}

/// The dither a save at `ty` uses (A4.4): the Save As `choice` when `ty` is lower than the file's
/// own depth, else the document's own, so a save at the file's depth stays bit-identical.
pub fn save_dither_for(doc: &DocState, ty: SampleType, choice: DitherSettings) -> DitherSettings {
    if depth_rank(ty) < depth_rank(SampleType::for_source(doc.source())) { choice } else { doc.source().dither }
}

/// [`save_aiff_kind`] with the Save As dither choice (A4.4), used when `ty` is below the file's depth.
pub fn save_dithered(
    doc: &DocState,
    target: &Path,
    format: SaveFormat,
    ty: SampleType,
    aiff: AiffKind,
    dither: DitherSettings,
    progress: &mut dyn FnMut(f64),
) -> Result<(), SaveError> {
    let hooks = Hooks { aiff, dither: Some(save_dither_for(doc, ty, dither)), ..no_hooks() };
    save_inner(doc, target, format, ty, &Part::whole(doc), progress, hooks)
}

/// Write a document part without changing the open document's save path.
pub fn write_file(doc: &DocState, target: &Path, kind: FileKind, part: &Part, progress: &mut dyn FnMut(f64)) -> Result<(), SaveError> {
    match kind {
        FileKind::Wav(ty) => save_inner(doc, target, SaveFormat::Wav, ty, part, progress, Hooks { relocate: false, ..no_hooks() }),
    }
}

#[doc(hidden)]
pub fn write_failing_after(doc: &DocState, target: &Path, ty: SampleType, part: &Part, fail_after: u64) -> Result<(), SaveError> {
    save_inner(doc, target, SaveFormat::Wav, ty, part, &mut |_| {}, Hooks { fail_after: Some(fail_after), relocate: false, ..no_hooks() })
}

/// [`save_wav`] that fails with an I/O error once `fail_after` frames are out (tests: a save
/// that dies halfway must leave the target whole).
#[doc(hidden)]
pub fn save_wav_failing_after(doc: &DocState, target: &Path, ty: SampleType, fail_after: u64) -> Result<(), SaveError> {
    save_failing_after(doc, target, SaveFormat::Wav, ty, fail_after)
}

/// [`save`] that fails with an I/O error once `fail_after` frames are out.
#[doc(hidden)]
pub fn save_failing_after(doc: &DocState, target: &Path, format: SaveFormat, ty: SampleType, fail_after: u64) -> Result<(), SaveError> {
    save_inner(doc, target, format, ty, &Part::whole(doc), &mut |_| {}, Hooks { fail_after: Some(fail_after), relocate: false, ..no_hooks() })
}

/// [`save_wav`] with the RIFF size above which the file is written as RF64 set to `threshold`
/// bytes instead of 4 GiB (tests: the RF64 writer without an 8 GB file).
#[doc(hidden)]
pub fn save_wav_rf64_over(doc: &DocState, target: &Path, ty: SampleType, threshold: u64) -> Result<(), SaveError> {
    save_inner(doc, target, SaveFormat::Wav, ty, &Part::whole(doc), &mut |_| {}, Hooks { rf64_over: threshold, ..no_hooks() })
}

fn save_inner(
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
    remove_leftover_temps(target);
    let tmp = TempFile::create(target, false).map_err(SaveError::Io)?;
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
    if let Err(e) = std::fs::rename(&tmp, target) {
        drop(file);
        // The Windows dev machine's review (2026-10-19): a failed save leaves nothing behind. The target is
        // untouched (the rename did not happen) and this save's temporary file goes too.
        let _ = std::fs::remove_file(&tmp);
        log::warn!(target: "wavcraft_core::save", "could not replace {}, the file is unchanged: {e}", target.display());
        return Err(SaveError::Io(io::Error::new(e.kind(), format!("could not replace the file ({e}); it is unchanged"))));
    }
    drop(file);
    // The file on disk now holds the chunks at new places: later saves copy from there. Only a
    // WAV has a RIFF chunk table to copy from; an AIFF or FLAC file must not be recorded.
    // A save without metadata holds none of the source's chunks, so it must not be recorded either.
    if hooks.relocate && hooks.metadata && format == SaveFormat::Wav {
        doc.source().relocated.set(target.to_path_buf(), written);
    }
    log::info!(target: "wavcraft_core::save", "saved {} frames as {} {} to {}", frames, ty.describe(), hooks.plain.map_or(format.name(), Container::describe), target.display());
    Ok(())
}

/// Stream the document into `file` in `format`; durable (synced) before it returns. Returns the
/// file and, for a WAV, the chunk table it now holds (empty for AIFF, FLAC and Vorbis).
fn write_stream(
    doc: &DocState,
    file: File,
    format: SaveFormat,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
) -> io::Result<(File, Vec<ChunkInfo>)> {
    if format == SaveFormat::Vorbis {
        return write_vorbis_stream(doc, file, part, progress, hooks).map(|file| (file, Vec::new()));
    }
    if format == SaveFormat::Mp3 {
        return write_mp3_stream(doc, file, part, progress, hooks).map(|file| (file, Vec::new()));
    }
    if let Some(container) = hooks.plain {
        // Wave64, CAF and AU have no RIFF chunk table: nothing is recorded for a later copy.
        return write_plain(doc, file, container, ty, part, progress, hooks).map(|file| (file, Vec::new()));
    }
    let frames = part.frames.end - part.frames.start;
    let channels = part.channels.len();
    let mut out = BufWriter::with_capacity(1 << 20, file);
    let mut table = Vec::new();
    match format {
        SaveFormat::Wav => {
            let out_channels = hooks.transform.map_or(channels, |c| c.borrow().channels);
            let ch16 = u16::try_from(out_channels).map_err(|_| invalid("too many channels for WAV"))?;
            let whole = part.frames.start == 0 && part.frames.end == doc.len_frames() && part.channels.iter().copied().eq(0..doc.channel_count());
            let (mut plan, mut source) = if whole && hooks.source_chunks { plan_chunks(doc, ty, hooks.metadata) } else { (vec![Item::Data], None) };
            if hooks.metadata {
                // A262: the caller's chunks go last, so the RIFF size and the relocation table cover them.
                plan.extend(hooks.extra.iter().map(|c| Item::Fresh { id: c.id, body: c.data.clone() }));
            }
            // More than two channels, or a speaker mask the file came with, is written as
            // WAVE_FORMAT_EXTENSIBLE with that mask (0 for an unlabelled file), so the count and
            // the labels survive a save (A134). The mask only applies when its speakers are these channels.
            let mask = crate::channels::usable_mask(doc.source().channel_mask, out_channels);
            let extensible = (out_channels > 2 || mask.is_some()).then(|| mask.unwrap_or(0));
            let spec = WavHeaderSpec {
                channels: ch16,
                sample_rate: doc.sample_rate(),
                ty,
                frames,
                extra: plan_extra(&plan),
                extensible,
                rf64_over: hooks.rf64_over,
            };
            let (data_len, mut pos) = write_header(&mut out, spec)?;
            for item in &plan {
                match item {
                    Item::Data => {
                        table.push(ChunkInfo { id: *b"data", offset: pos, size: data_len });
                        out.write_all(b"data")?;
                        out.write_all(&u32::try_from(data_len).unwrap_or(u32::MAX).to_le_bytes())?;
                        write_pcm(&mut out, doc, ty, part, progress, hooks, false)?;
                        if data_len & 1 == 1 {
                            out.write_all(&[0])?;
                        }
                        pos += 8 + data_len + (data_len & 1);
                    }
                    Item::Fresh { id, body } => {
                        table.push(ChunkInfo { id: *id, offset: pos, size: body.len() as u64 });
                        out.write_all(id)?;
                        out.write_all(&(body.len() as u32).to_le_bytes())?;
                        out.write_all(body)?;
                        if body.len() & 1 == 1 {
                            out.write_all(&[0])?;
                        }
                        pos += 8 + body.len() as u64 + (body.len() as u64 & 1);
                    }
                    Item::Copy(c) => {
                        use std::io::{Read, Seek, SeekFrom};
                        let f = source.as_mut().ok_or_else(|| io::Error::other("the source file went away"))?;
                        f.seek(SeekFrom::Start(c.offset + 8))?;
                        table.push(ChunkInfo { id: c.id, offset: pos, size: c.size });
                        out.write_all(&c.id)?;
                        out.write_all(&(c.size as u32).to_le_bytes())?;
                        let copied = io::copy(&mut f.take(c.size), &mut out)?;
                        if copied != c.size {
                            return Err(io::Error::new(
                                io::ErrorKind::UnexpectedEof,
                                format!("the {} chunk of the source file changed while saving", c.id_str()),
                            ));
                        }
                        if c.size & 1 == 1 {
                            out.write_all(&[0])?;
                        }
                        pos += 8 + c.size + (c.size & 1);
                    }
                }
            }
        }
        SaveFormat::Aiff => {
            let ch16 = i16::try_from(channels).map_err(|_| invalid("too many channels for AIFF"))?;
            // f100 (A184): the markers go after the audio as one `MARK` chunk, for a whole-document
            // save with metadata on (A262 off drops markers with the rest).
            let whole = part.frames.start == 0 && part.frames.end == doc.len_frames() && part.channels.iter().copied().eq(0..doc.channel_count());
            let marks = if whole && hooks.metadata { doc.markers().to_aiff_mark() } else { Vec::new() };
            let data_len = write_aiff_header(&mut out, ch16, doc.sample_rate(), ty, frames, hooks.aiff, marks.len() as u64)?;
            // Big-endian, except little-endian integers (`sowt`); float is always `fl32`.
            let big = !(hooks.aiff == AiffKind::AifcSowt && ty != SampleType::Float32);
            write_pcm(&mut out, doc, ty, part, progress, hooks, big)?;
            if data_len & 1 == 1 {
                out.write_all(&[0])?;
            }
            out.write_all(&marks)?;
        }
        SaveFormat::Flac => {
            let bits = if ty == SampleType::Int16 { 16 } else { 24 };
            let ch8 = check_flac_params(channels, doc.sample_rate(), bits, frames)?;
            let cfg = flac_config(doc.sample_rate(), ch8, bits as u8);
            let block_size = usize::from(cfg.block_size);
            let mut enc = FlacEncoder::new(cfg).map_err(|e| invalid(&e.to_string()))?;
            out.write_all(&enc.header(&[]))?;
            let mut dithers: Vec<Ditherer> = (0..channels).map(|ch| Ditherer::new(&hooks.dither.unwrap_or(doc.source().dither), ch)).collect();
            let mut planar = vec![Vec::with_capacity(block_size); channels];
            stream_samples(doc, part, progress, hooks, |bufs, n| {
                for start in (0..n).step_by(block_size) {
                    let end = (start + block_size).min(n);
                    for ((b, d), p) in bufs.iter().zip(dithers.iter_mut()).zip(planar.iter_mut()) {
                        p.clear();
                        p.extend(b[start..end].iter().map(|&x| d.quantize(x, bits)));
                    }
                    let refs: Vec<&[i32]> = planar.iter().map(Vec::as_slice).collect();
                    let bytes = enc.encode(&refs).map_err(|e| invalid(&e.to_string()))?;
                    out.write_all(&bytes)?;
                }
                Ok(())
            })?;
            out.write_all(&enc.finish())?;
            out.flush()?;
            out.seek(SeekFrom::Start(STREAMINFO_OFFSET))?;
            out.write_all(&enc.streaminfo())?;
        }
        SaveFormat::Vorbis => return Err(invalid("Vorbis has its own writer")),
        SaveFormat::Mp3 => return Err(invalid("MP3 has its own writer")),
    }
    let file = out.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok((file, table))
}

/// Wave64, CAF or AU: the header, then the samples of `part` (big-endian for CAF and AU), padded
/// as the container asks, durable before it returns.
fn write_plain(
    doc: &DocState,
    file: File,
    container: Container,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
) -> io::Result<File> {
    let frames = part.frames.end - part.frames.start;
    let channels = u16::try_from(part.channels.len()).map_err(|_| invalid("too many channels"))?;
    let rate = doc.sample_rate();
    let mut out = BufWriter::with_capacity(1 << 20, file);
    let data_len = match container {
        Container::W64 => write_w64_header(&mut out, channels, rate, ty, frames)?,
        Container::Caf => write_caf_header(&mut out, channels, rate, ty, frames)?,
        Container::Au => write_au_header(&mut out, channels, rate, ty, frames)?,
        Container::Wav => return Err(invalid("WAV has its own writer")),
    };
    write_pcm(&mut out, doc, ty, part, progress, hooks, container.big_endian())?;
    // Wave64 pads its data to a multiple of 8 bytes; CAF and AU do not pad.
    let pad = match container {
        Container::W64 => (8 - data_len % 8) % 8,
        _ => 0,
    };
    out.write_all(&[0u8; 8][..pad as usize])?;
    let file = out.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok(file)
}

/// The PCM samples of `part` in `ty`, written to `out` (`big`: big-endian).
fn write_pcm(
    out: &mut impl Write,
    doc: &DocState,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
    big: bool,
) -> io::Result<()> {
    let mut xf = hooks.transform.map(|c| c.borrow_mut());
    let out_channels = xf.as_ref().map_or(part.channels.len(), |t| t.channels);
    let mut tbufs = vec![vec![0f32; BLOCK_FRAMES]; if xf.is_some() { out_channels } else { 0 }];
    let mut bytes = Vec::with_capacity(BLOCK_FRAMES * out_channels * ty.bytes());
    // A163: one quantiser per written channel for the whole file, so its noise and filter state
    // carry across blocks. With the document's dither off it is plain [`quantize`].
    let mut dithers: Vec<Ditherer> = (0..out_channels).map(|ch| Ditherer::new(&hooks.dither.unwrap_or(doc.source().dither), ch)).collect();
    stream_samples(doc, part, progress, hooks, |bufs, n| {
        let bufs: &[Vec<f32>] = match xf.as_mut() {
            Some(t) => {
                (t.apply)(bufs, n, &mut tbufs)?;
                &tbufs
            }
            None => bufs,
        };
        bytes.clear();
        for i in 0..n {
            for (buf, dither) in bufs.iter().zip(dithers.iter_mut()) {
                push_sample(&mut bytes, buf[i], ty, big, dither);
            }
        }
        out.write_all(&bytes)
    })
}

/// Read `part` 64 K frames at a time and hand each block to `emit` with the number of frames
/// filled. The one sample loop: progress and the test failure point live here, for every format.
pub(super) fn stream_samples(
    doc: &DocState,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
    mut emit: impl FnMut(&[Vec<f32>], usize) -> io::Result<()>,
) -> io::Result<()> {
    let frames = part.frames.end - part.frames.start;
    let mut bufs = vec![vec![0f32; BLOCK_FRAMES]; part.channels.len()];
    let mut at = 0u64;
    while at < frames {
        if cancelled(hooks) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        let n = (frames - at).min(BLOCK_FRAMES as u64) as usize;
        for (&ch, buf) in part.channels.iter().zip(bufs.iter_mut()) {
            let got = doc.read(ch, part.frames.start + at, &mut buf[..n])?;
            if got != n {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, format!("channel {ch} gave {got} of {n} frames at {at}")));
            }
        }
        emit(&bufs, n)?;
        at += n as u64;
        if hooks.fail_after.is_some_and(|f| at >= f && at < frames) {
            return Err(io::Error::other("test: the disk went away"));
        }
        progress(at as f64 / frames as f64);
        if !hooks.block_delay.is_zero() {
            std::thread::sleep(hooks.block_delay);
        }
    }
    if cancelled(hooks) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
    }
    Ok(())
}

/// Whether the save has been asked to stop (A263).
pub(super) fn cancelled(hooks: Hooks) -> bool {
    hooks.cancel.is_some_and(|c| c.load(Ordering::Relaxed))
}

/// One sample as bytes: little-endian unless `big`.
fn push_sample(bytes: &mut Vec<u8>, x: f32, ty: SampleType, big: bool, dither: &mut Ditherer) {
    let mut quantize = |x: f32, bits: u32| dither.quantize(x, bits);
    match (ty, big) {
        (SampleType::Int16, false) => bytes.extend_from_slice(&(quantize(x, 16) as i16).to_le_bytes()),
        (SampleType::Int16, true) => bytes.extend_from_slice(&(quantize(x, 16) as i16).to_be_bytes()),
        (SampleType::Int24, false) => bytes.extend_from_slice(&quantize(x, 24).to_le_bytes()[..3]),
        (SampleType::Int24, true) => bytes.extend_from_slice(&quantize(x, 24).to_be_bytes()[1..]),
        (SampleType::Int32, false) => bytes.extend_from_slice(&quantize(x, 32).to_le_bytes()),
        (SampleType::Int32, true) => bytes.extend_from_slice(&quantize(x, 32).to_be_bytes()),
        (SampleType::Float32, false) => bytes.extend_from_slice(&x.to_le_bytes()),
        (SampleType::Float32, true) => bytes.extend_from_slice(&x.to_be_bytes()),
        (SampleType::Float64, false) => bytes.extend_from_slice(&f64::from(x).to_le_bytes()),
        (SampleType::Float64, true) => bytes.extend_from_slice(&f64::from(x).to_be_bytes()),
    }
}

pub(super) fn flac_config(sample_rate: u32, channels: u8, bits: u8) -> FlacEncoderConfig {
    let mut cfg = FlacEncoderConfig::new(sample_rate, channels, bits);
    // Level 0 skips LPC and stereo search (~3x faster than default level 5, closest to the old encoder).
    cfg.level = 0;
    cfg
}

/// Validates FLAC stream parameters against RFC 9639 / decoder limits before encoding.
pub(super) fn check_flac_params(channels: usize, sample_rate: u32, bits: u32, frames: u64) -> io::Result<u8> {
    if channels == 0 || channels > 8 {
        return Err(invalid(&format!("FLAC supports 1 to 8 channels, not {channels}")));
    }
    if sample_rate == 0 || sample_rate > 655_350 {
        return Err(invalid(&format!("FLAC cannot store a sample rate of {sample_rate} Hz")));
    }
    if !matches!(bits, 16 | 24) {
        return Err(invalid("FLAC is written as 16 or 24 bit"));
    }
    if frames >= 1u64 << 36 {
        return Err(invalid("too many frames for FLAC"));
    }
    Ok(channels as u8)
}

/// Write `bytes` to `target` with the same care as a WAV save (f117, the session file): a fresh
/// exclusive temporary file beside it (owner-only on Unix when `owner_only`), written, synced to
/// disk, then renamed over the target; the folder is synced after. Any failure removes the
/// temporary file and leaves the target as it was.
pub fn write_file_atomic(target: &Path, bytes: &[u8], owner_only: bool) -> io::Result<()> {
    remove_leftover_temps(target);
    let TempFile { path: tmp, mut file } = TempFile::create(target, owner_only)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    if let Err(e) = written {
        drop(file);
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp, target) {
        drop(file);
        let _ = std::fs::remove_file(&tmp);
        return Err(io::Error::new(e.kind(), format!("could not replace {} ({e}); it is unchanged", target.display())));
    }
    drop(file);
    #[cfg(unix)]
    if let Some(dir) = target.parent().filter(|d| !d.as_os_str().is_empty())
        && let Ok(d) = File::open(dir)
    {
        let _ = d.sync_all(); // best effort: the rename itself is done
    }
    Ok(())
}

/// `x` (full scale ±1) as a `bits`-bit integer, rounded and clamped; NaN is 0.
/// Returns `0` when `bits` is outside `1..=32`.
pub fn quantize(x: f32, bits: u32) -> i32 {
    if !(1..=32).contains(&bits) {
        return 0;
    }
    let scale = (1u64 << (bits - 1)) as f64;
    let x = if x.is_nan() { 0.0 } else { f64::from(x) };
    (x * scale).round().clamp(-scale, scale - 1.0) as i32
}

pub(super) fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantize_guards_out_of_range_bits_and_non_finite_samples() {
        assert_eq!(quantize(0.5, 0), 0);
        assert_eq!(quantize(0.5, 33), 0);
        assert_eq!(quantize(0.5, 65), 0);
        assert_eq!(quantize(f32::NAN, 16), 0);
        assert_eq!(quantize(f32::INFINITY, 16), 32_767);
        assert_eq!(quantize(f32::NEG_INFINITY, 16), -32_768);
        assert_eq!(quantize(1.0, 32), i32::MAX);
        assert_eq!(quantize(-1.0, 32), i32::MIN);
    }
}
