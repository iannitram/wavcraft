use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use soundcraft_model::TrackId;
use soundcraft_model::time::{Range, Samples};

use crate::multitrack::MtError;

use super::err;
use super::takes::TakePlan;

/// Seconds of audio between header patches (and syncs) of a take file being written.
pub const PATCH_EVERY: f64 = 0.25;
/// Frames the fake input delivers at a time.
pub const FAKE_BLOCK: usize = 480;
/// How many input channels the fake input has.
pub const FAKE_CHANNELS: usize = 8;

/// Whether `WAVCRAFT_FAKE_INPUT=1` is set.
pub fn fake_input() -> bool {
    std::env::var_os("WAVCRAFT_FAKE_INPUT").is_some_and(|v| v == "1")
}

/// Frames `[at, at + n)` of fake input channel `ch` (0-based).
pub fn fake_samples(ch: usize, at: u64, n: usize, rate: u32) -> Vec<f32> {
    let hz = 220.0 * (ch as f64 + 1.0);
    (0..n).map(|i| (0.25 * (2.0 * std::f64::consts::PI * hz * (at + i as u64) as f64 / f64::from(rate)).sin()) as f32).collect()
}

/// What a stopped recording left: the takes whose files hold audio (placeable) and one message
/// per track that had a problem. A track can be in both: a disk-full mid-take still leaves
/// the audio written before it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StopReport {
    pub written: Vec<Written>,
    pub failures: Vec<String>,
}

/// A take file that was written: where, and how many frames.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub track: TrackId,
    pub path: PathBuf,
    pub frames: u64,
}

/// A take file being written. The header is a complete 32-bit float WAV header from the first
/// byte; its sizes are patched and synced as audio arrives.
pub struct TakeWriter {
    pub(super) file: File,
    channels: usize,
    rate: u32,
    frames: u64,
    since_patch: u64,
}

const HEADER: u64 = 44;

impl TakeWriter {
    pub fn create(path: &Path, channels: usize, rate: u32) -> std::io::Result<TakeWriter> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut file = std::fs::OpenOptions::new().write(true).read(true).create_new(true).open(path)?;
        let ch = u16::try_from(channels).map_err(|_| std::io::Error::other("too many channels"))?;
        let mut h = Vec::with_capacity(44);
        h.extend_from_slice(b"RIFF");
        h.extend_from_slice(&36u32.to_le_bytes());
        h.extend_from_slice(b"WAVEfmt ");
        h.extend_from_slice(&16u32.to_le_bytes());
        h.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
        h.extend_from_slice(&ch.to_le_bytes());
        h.extend_from_slice(&rate.to_le_bytes());
        h.extend_from_slice(&(rate * u32::from(ch) * 4).to_le_bytes());
        h.extend_from_slice(&(ch * 4).to_le_bytes());
        h.extend_from_slice(&32u16.to_le_bytes());
        h.extend_from_slice(b"data");
        h.extend_from_slice(&0u32.to_le_bytes());
        file.write_all(&h)?;
        file.sync_data()?;
        Ok(TakeWriter { file, channels, rate, frames: 0, since_patch: 0 })
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Append planar blocks (one slice per channel, equal lengths).
    pub fn write(&mut self, planar: &[Vec<f32>]) -> std::io::Result<()> {
        let n = planar.first().map_or(0, Vec::len);
        let mut buf = Vec::with_capacity(n * self.channels * 4);
        for i in 0..n {
            for ch in planar {
                buf.extend_from_slice(&ch.get(i).copied().unwrap_or(0.0).to_le_bytes());
            }
        }
        self.file.write_all(&buf)?;
        self.frames += n as u64;
        self.since_patch += n as u64;
        if self.since_patch as f64 >= PATCH_EVERY * f64::from(self.rate) {
            self.patch()?;
        }
        Ok(())
    }

    fn patch(&mut self) -> std::io::Result<()> {
        let data = (self.frames * self.channels as u64 * 4).min(u64::from(u32::MAX - 36)) as u32;
        self.file.seek(SeekFrom::Start(4))?;
        self.file.write_all(&(36 + data).to_le_bytes())?;
        self.file.seek(SeekFrom::Start(HEADER - 4))?;
        self.file.write_all(&data.to_le_bytes())?;
        self.file.seek(SeekFrom::End(0))?;
        self.file.sync_data()?;
        self.since_patch = 0;
        Ok(())
    }

    pub fn finish(mut self) -> std::io::Result<u64> {
        self.patch()?;
        Ok(self.frames)
    }
}

/// A recording under way: a thread feeding every plan's take file from the input, paced by the
/// clock like a device would be.
pub struct Recorder {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<StopReport>>,
    /// The session frame the takes start at.
    pub start: Samples,
    pub plans: Vec<TakePlan>,
    /// The punch range the takes are cut to when placed (f126), fixed when recording starts.
    pub punch: Option<Range>,
}

impl Recorder {
    /// Start recording `plans` at session frame `start`. Without `WAVCRAFT_FAKE_INPUT=1` this
    /// is refused: capture from a real device is not built yet.
    pub fn start(plans: Vec<TakePlan>, rate: u32, start: Samples) -> Result<Recorder, MtError> {
        if plans.is_empty() {
            return err("no track is armed: TRACK arm <track> input=<ch>");
        }
        if !fake_input() {
            return err("recording from a real input device is not built yet; set WAVCRAFT_FAKE_INPUT=1 for the synthetic input");
        }
        Self::start_fake(plans, rate, start)
    }

    /// Start recording the synthetic input without looking at the environment (tests; `start`
    /// calls it once it has checked `WAVCRAFT_FAKE_INPUT`). Never opens a device.
    pub fn start_fake(plans: Vec<TakePlan>, rate: u32, start: Samples) -> Result<Recorder, MtError> {
        let mut writers = Vec::new();
        for p in &plans {
            let w = TakeWriter::create(&p.path, p.inputs.len(), rate)
                .map_err(|e| MtError(format!("cannot create the take file {}: {e}", p.path.display())))?;
            writers.push((p.clone(), w));
        }
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("wavcraft-fake-input".into())
            .spawn(move || run_fake(writers, rate, &flag))
            .map_err(|e| MtError(format!("cannot start the input thread: {e}")))?;
        Ok(Recorder { stop, thread: Some(thread), start, plans, punch: None })
    }

    /// Stop, finish the files, and say what was written.
    pub fn stop(mut self) -> Result<StopReport, MtError> {
        self.stop.store(true, Ordering::SeqCst);
        match self.thread.take().map(std::thread::JoinHandle::join) {
            Some(Ok(r)) => Ok(r),
            _ => err("the input thread failed"),
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

pub(super) fn run_fake(writers: Vec<(TakePlan, TakeWriter)>, rate: u32, stop: &AtomicBool) -> StopReport {
    let mut writers: Vec<(TakePlan, TakeWriter, bool)> = writers.into_iter().map(|(p, w)| (p, w, true)).collect();
    let mut report = StopReport::default();
    let t0 = Instant::now();
    let mut at = 0u64;
    while !stop.load(Ordering::SeqCst) && writers.iter().any(|w| w.2) {
        let due = t0 + Duration::from_secs_f64((at + FAKE_BLOCK as u64) as f64 / f64::from(rate));
        let now = Instant::now();
        if due > now {
            std::thread::sleep((due - now).min(Duration::from_millis(20)));
            if Instant::now() < due {
                continue;
            }
        }
        // One track failing (disk full, file gone) stops that track only: the others go on.
        for (plan, w, live) in writers.iter_mut().filter(|w| w.2) {
            let planar: Vec<Vec<f32>> = plan.inputs.iter().map(|c| fake_samples(*c, at, FAKE_BLOCK, rate)).collect();
            if let Err(e) = w.write(&planar) {
                report.failures.push(format!("writing {}: {e}", plan.path.display()));
                *live = false;
            }
        }
        at += FAKE_BLOCK as u64;
    }
    // Finish every writer, whatever the others did: each result is kept on its own.
    for (plan, w, _) in writers {
        match w.finish() {
            Ok(f) => report.written.push(Written { track: plan.track, path: plan.path, frames: f }),
            Err(e) => report.failures.push(format!("finishing {}: {e}", plan.path.display())),
        }
    }
    report
}

/// Read a take file's header the way a crashed one is read: the frames its data size claims,
/// capped by what the file holds. `None` when it is not a WAV this module wrote.
pub fn readable_frames(path: &Path) -> Option<(usize, u32, u64)> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut h = [0u8; 44];
    f.read_exact(&mut h).ok()?;
    if &h[0..4] != b"RIFF" || &h[8..16] != b"WAVEfmt " || &h[36..40] != b"data" {
        return None;
    }
    let ch = usize::from(u16::from_le_bytes([h[22], h[23]]));
    let rate = u32::from_le_bytes([h[24], h[25], h[26], h[27]]);
    let data = u64::from(u32::from_le_bytes([h[40], h[41], h[42], h[43]])).min(len.saturating_sub(HEADER));
    Some((ch, rate, data / (ch.max(1) as u64 * 4)))
}
