//! Recording a take in the window (roadmap C020-C024): the dialog, the live input (a real device
//! or the fake one chosen by `WAVCRAFT_FAKE_INPUT`), and the status readout. The audio path
//! itself is `wavcraft_core::record`.

mod args;
mod dialog;
mod monitor;
mod status;
#[cfg(test)]
mod tests;

pub use args::{DEFAULT_PREROLL_MS, Max, parse_start_args, record_dir};
#[cfg(test)]
pub use args::{StartOpts, record_dir_from};
use args::{mic_blocked_hint, open_error_text};

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use wavcraft_core::DocState;
use wavcraft_core::doc::rec_edit::{RecMode, RecPlan, RecTarget};
use wavcraft_core::record::{self, FakeInput, FakeSpec, MonitorRing, RecFormat, Recorder, Ring, Take};
use wavcraft_core::space::free_space;

use crate::rec_input::Lost;
use monitor::{Mon, MonStats, NullSink};
use status::sample_clips;

/// Where the audio comes from while a take runs.
enum Source {
    Fake(FakeInput),
    Device(cpal::Stream),
}

struct Active {
    monitor: Option<Mon>,
    recorder: Recorder,
    source: Source,
    ring: Arc<Ring>,
    /// Set when the input device goes away; the take then stops and keeps its frames.
    lost: Arc<Lost>,
    dir: PathBuf,
    device: String,
    free: Option<u64>,
    free_at: Instant,
    /// The newest peak, decaying; and whether any sample reached full scale.
    peak: f32,
    clipped: bool,
    /// The loudest sample of the whole take, and whether its silence hint has been handed out.
    top_peak: f32,
    hint_shown: bool,
    /// Stop by itself after this many recorded frames (C028); paused time does not count.
    max_frames: Option<u64>,
    /// Where in the file (frames) each resume after a pause begins (C029).
    resumes: Vec<u64>,
    /// Dropped frames already reported in the log (C035).
    logged_dropped: u64,
    warn_at: Instant,
}

/// A take waiting for its start time (C028).
struct Armed {
    at: Instant,
    fmt: RecFormat,
    max_secs: Option<u64>,
}

/// A recording that goes into the open document (C026, C027, C030) instead of a new file.
pub struct IntoDoc {
    pub plan: RecPlan,
    /// The document state the recording started from; the take is only brought in if the
    /// document is still exactly this when it ends.
    pub base: Arc<DocState>,
    pub doc_id: u64,
    punch: Option<Punch>,
}

/// A punch-in waiting for the playhead to reach the selection.
struct Punch {
    /// Where playback began (frames), for the clock used when nothing is playing.
    from: u64,
    began: Instant,
    rate: u32,
    open: bool,
}

#[derive(Default)]
pub struct Recording {
    active: Option<Active>,
    armed: Option<Armed>,
    /// How the last timed start went: (milliseconds after its due time, an open or save was running).
    pub last_timed: Option<(u64, bool)>,
    /// The format of the last take started; Quick Record (C031) and the dialog begin from it.
    last_fmt: Option<RecFormat>,
    /// File › New Recording…: the format being chosen while the dialog is up.
    pub dialog: Option<RecFormat>,
    /// The dialog's "Record to": `None` is a new file.
    pub dialog_mode: Option<RecMode>,
    pub dialog_target: RecTarget,
    /// Set while a take is being recorded into the open document.
    into: Option<IntoDoc>,
    /// The preference: hear the input while recording (C025). Off unless the owner turns it on.
    pub monitor_default: bool,
    /// The preference `input_device`: the input a take records from; `None` is the system default.
    pub input_device: Option<String>,
    /// The preference `recordings_folder`; `None` is the default folder.
    pub recordings_folder: Option<PathBuf>,
    /// `RECORD start monitor=`: this take only; taken by the next start.
    pub monitor_override: Option<bool>,
    /// What monitoring did during the last take, and the input latency the device reported for it.
    last_monitor: MonStats,
    last_latency_us: Option<u64>,
    /// The record offset applied to the last take put into a document: (ms, frames).
    pub last_offset: Option<(u32, u64)>,
}

impl Recording {
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// The silence hint for the take running now, given once: `Some` the first time
    /// [`mic_blocked_hint`] applies to it on `os`, then `None` for the rest of that take.
    pub fn take_hint(&mut self, os: &str) -> Option<String> {
        let a = self.active.as_mut()?;
        if a.hint_shown {
            return None;
        }
        let hint = mic_blocked_hint(os, a.recorder.status().frames, a.recorder.format().rate, a.top_peak)?;
        a.hint_shown = true;
        Some(hint)
    }

    /// The channel count of the input a take would record from: `None` with the fake input
    /// (it has no device) or when no input device has a usable config.
    pub fn device_channels(&self) -> Option<u16> {
        match FakeSpec::from_env() {
            Ok(Some(_)) | Err(_) => None,
            Ok(None) => crate::rec_input::default_channels(self.input_device.as_deref()),
        }
    }

    /// The format for a new take: the last format used, else the first format with the
    /// microphone's channel count (48 kHz, 24-bit; mono with no device).
    pub fn start_format(&self, device_channels: Option<u16>) -> RecFormat {
        self.last_fmt.unwrap_or_else(|| crate::rec_input::first_format(device_channels))
    }

    /// Remember that the take now starting goes into the document (`plan`, checked by the caller).
    /// For a punch-in, `from` is where playback begins.
    pub fn set_into(&mut self, plan: RecPlan, base: Arc<DocState>, doc_id: u64, punch_from: Option<u64>, rate: u32) {
        let punch = punch_from.map(|from| Punch { from, began: Instant::now(), rate, open: false });
        self.into = Some(IntoDoc { plan, base, doc_id, punch });
    }

    pub fn going_into_doc(&self) -> Option<&IntoDoc> {
        self.into.as_ref()
    }

    /// The plan of the take that just stopped (or was never started), if it was going into the
    /// document.
    pub fn take_into(&mut self) -> Option<IntoDoc> {
        self.into.take()
    }

    /// A punch-in lets the input through once the playhead (`playing_at` when something plays,
    /// else a clock from where playback began) reaches the selection. Call it every frame.
    pub fn punch_tick(&mut self, playing_at: Option<usize>) {
        let (Some(a), Some(into)) = (self.active.as_ref(), self.into.as_mut()) else { return };
        let Some(p) = into.punch.as_mut().filter(|p| !p.open) else { return };
        let clock = p.from as f64 + p.began.elapsed().as_secs_f64() * f64::from(p.rate);
        let at = playing_at.map_or(clock, |x| x as f64);
        if at >= into.plan.selection.start as f64 {
            p.open = true;
            a.ring.set_paused(false);
            log::info!(target: "wavcraft", "punch-in: recording from the selection's start (playhead at frame {at:.0})");
        }
    }

    /// True while a punch-in is still playing its preroll.
    pub fn punch_waiting(&self) -> bool {
        self.into.as_ref().and_then(|i| i.punch.as_ref()).is_some_and(|p| !p.open)
    }

    pub fn is_armed(&self) -> bool {
        self.armed.is_some()
    }

    /// Wait `delay` and then start (C028). The caller polls [`Recording::due`].
    pub fn arm(&mut self, want: RecFormat, delay: Duration, max_secs: Option<u64>) -> Result<(), String> {
        if self.active.is_some() || self.armed.is_some() {
            return Err("already recording or waiting to".to_string());
        }
        let fmt = want.validate()?;
        log::info!(target: "wavcraft", "recording armed: starts in {} s{}", delay.as_secs(), max_secs.map_or(String::new(), |m| format!(", stops after {m} s")));
        self.armed = Some(Armed { at: Instant::now() + delay, fmt, max_secs });
        Ok(())
    }

    /// Give up waiting for the start time. True when something was armed.
    pub fn disarm(&mut self) -> bool {
        self.armed.take().is_some()
    }

    /// The armed take when its time has come.
    pub fn due(&mut self) -> Option<(RecFormat, Option<u64>)> {
        if self.armed.as_ref().is_some_and(|a| Instant::now() >= a.at) {
            return self.armed.take().map(|a| {
                self.last_timed = Some((Instant::now().saturating_duration_since(a.at).as_millis() as u64, false));
                (a.fmt, a.max_secs)
            });
        }
        None
    }

    /// Pause (true) or resume (false) the take. Returns false when not recording or no change.
    pub fn set_paused(&mut self, pause: bool) -> bool {
        if self.punch_waiting() {
            return false;
        }
        let Some(a) = self.active.as_mut() else { return false };
        if a.ring.is_paused() == pause {
            return false;
        }
        a.ring.set_paused(pause);
        if pause {
            log::info!(target: "wavcraft", "recording paused at {} frames", a.ring.accepted_frames());
        } else {
            let at = a.ring.accepted_frames();
            a.resumes.push(at);
            log::info!(target: "wavcraft", "recording resumed at frame {at} of the file");
        }
        true
    }

    pub fn is_paused(&self) -> bool {
        self.active.as_ref().is_some_and(|a| a.ring.is_paused())
    }

    /// True once a timed take has recorded its maximum.
    pub fn max_reached(&self) -> bool {
        self.active.as_ref().is_some_and(|a| a.max_frames.is_some_and(|m| a.recorder.status().frames >= m))
    }

    /// Start a take in the recordings folder. Returns the new file's path.
    pub fn start(&mut self, want: RecFormat, max_secs: Option<u64>) -> Result<PathBuf, String> {
        self.start_with(want, max_secs.map(Max::Secs), false)
    }

    /// [`start`](Self::start) with a limit in seconds or frames, and optionally with the input
    /// held back (discarded, not counted as dropped) until [`punch_tick`](Self::punch_tick) lets
    /// it through.
    pub fn start_with(&mut self, want: RecFormat, max: Option<Max>, held: bool) -> Result<PathBuf, String> {
        if self.active.is_some() {
            return Err("already recording".to_string());
        }
        self.armed = None;
        let want = want.validate()?;
        let dir = record_dir(self.recordings_folder.as_deref())?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let make = |fmt: RecFormat| record::create_take(&dir, fmt, now).map_err(|e| format!("cannot make a take in {}: {e}", dir.display()));
        let want_monitor = self.monitor_override.take().unwrap_or(self.monitor_default);
        let monitor;
        let (recorder, source, ring, device, lost) = match FakeSpec::from_env()? {
            Some(spec) => {
                let tones = spec.tones_for(want)?;
                let ring_frames = spec.ring_ms.map_or(want.rate as usize * 2, |ms| (want.rate as usize * ms as usize / 1000).max(1));
                let mon = want_monitor.then(|| MonitorRing::new(crate::rec_input::monitor_frames(want.rate), want.channels));
                let ring = Ring::with_monitor(ring_frames, want.channels, mon.clone());
                monitor = mon.map(|ring| (ring, want.rate));
                ring.set_paused(held);
                let recorder =
                    Recorder::start_stalled(make(want)?, ring.clone(), Duration::from_millis(u64::from(spec.stall_ms))).map_err(|e| e.to_string())?;
                let fake = FakeInput::spawn(spec, want, ring.clone()).map_err(|e| e.to_string())?;
                let device = format!("fake sine {} Hz", tones.iter().map(f64::to_string).collect::<Vec<_>>().join(" + "));
                (recorder, Source::Fake(fake), ring, device, Arc::new(Lost::new()))
            }
            None => {
                let opened = crate::rec_input::open(want, want_monitor, self.input_device.as_deref())
                    .map_err(|e| open_error_text(std::env::consts::OS, &e))?;
                monitor = opened.monitor.clone().map(|m| (m, opened.fmt.rate));
                opened.ring.set_paused(held);
                let recorder = Recorder::start(make(opened.fmt)?, opened.ring.clone()).map_err(|e| e.to_string())?;
                cpal::traits::StreamTrait::play(&opened.stream).map_err(|e| format!("cannot start the input: {e}"))?;
                (recorder, Source::Device(opened.stream), opened.ring, opened.device, opened.lost)
            }
        };
        let path = recorder.path().to_path_buf();
        let fmt = recorder.format();
        self.last_fmt = Some(fmt);
        log::info!(target: "wavcraft", "recording {} from {device}: {fmt:?}{}", path.display(), max.map_or(String::new(), |m| format!(", stops after {m}")));
        let null_sink = std::env::var("WAVCRAFT_MONITOR_SINK").is_ok_and(|v| v == "null");
        let monitor = monitor.map(|(ring, rate)| Mon { sink: null_sink.then(|| NullSink::spawn(ring.clone())), ring, rate, audible: true });
        if monitor.is_some() {
            log::info!(target: "wavcraft", "input monitoring on{}", if null_sink { " (to a null sink)" } else { "" });
        }
        self.active = Some(Active {
            monitor,
            recorder,
            source,
            ring,
            lost,
            dir,
            device,
            free: None,
            free_at: Instant::now() - Duration::from_secs(10),
            peak: 0.0,
            clipped: false,
            top_peak: 0.0,
            hint_shown: false,
            max_frames: max.map(|m| match m {
                Max::Secs(s) => s * u64::from(fmt.rate),
                Max::Frames(f) => f,
            }),
            resumes: Vec::new(),
            logged_dropped: 0,
            warn_at: Instant::now() - Duration::from_secs(10),
        });
        self.refresh();
        Ok(path)
    }

    /// The monitoring queue and its rate when the output should play it (not with the null sink).
    pub fn monitor_for_output(&self) -> Option<(Arc<MonitorRing>, u32)> {
        let m = self.active.as_ref()?.monitor.as_ref()?;
        (m.audible && m.sink.is_none()).then(|| (m.ring.clone(), m.rate))
    }

    /// The output could not take the monitor: say it is not heard.
    pub fn set_monitor_audible(&mut self, audible: bool) {
        if let Some(m) = self.active.as_mut().and_then(|a| a.monitor.as_mut()) {
            m.audible = audible;
        }
    }

    /// The input latency the device reported for the last take, if it did (C010).
    pub fn last_reported_latency_us(&self) -> Option<u64> {
        self.last_latency_us
    }

    /// Stop the input, then finish the take (queue drained, header final, file synced).
    pub fn stop(&mut self) -> Option<Take> {
        let a = self.active.take()?;
        self.last_latency_us = a.ring.reported_latency_us();
        if let Some(m) = &a.monitor {
            self.last_monitor = MonStats::of(m);
            log::info!(target: "wavcraft", "input monitoring: {} frames heard, {} dropped, {} underrun", self.last_monitor.played, self.last_monitor.overflow, self.last_monitor.underrun);
        } else {
            self.last_monitor = MonStats::default();
        }
        match a.source {
            Source::Fake(f) => f.stop(),
            Source::Device(s) => drop(s),
        }
        if !a.resumes.is_empty() {
            log::info!(target: "wavcraft", "take {} was paused and resumed at frames {:?}", a.recorder.path().display(), a.resumes);
        }
        let take = a.recorder.stop();
        log::info!(target: "wavcraft", "take {} finished: {} frames, {} dropped, error {:?}", take.path.display(), take.frames, take.dropped_frames, take.error);
        Some(take)
    }

    /// Once per frame: the meter, the free space (once a second). Returns the writer's error
    /// when it stopped early (the caller then stops the take).
    pub fn refresh(&mut self) -> Option<String> {
        let a = self.active.as_mut()?;
        let p = a.ring.take_peak();
        a.peak = p.max(a.peak * 0.9);
        a.clipped |= sample_clips(p);
        a.top_peak = a.top_peak.max(p);
        let dropped = a.ring.dropped_frames();
        if dropped > a.logged_dropped && a.warn_at.elapsed() >= Duration::from_secs(1) {
            a.warn_at = Instant::now();
            let ms = dropped * 1000 / u64::from(a.recorder.format().rate.max(1));
            log::warn!(target: "wavcraft", "recording: {dropped} frames (about {ms} ms) lost so far because the disk fell behind; the take is kept");
            a.logged_dropped = dropped;
        }
        if a.free_at.elapsed() >= Duration::from_secs(1) {
            a.free = free_space(&a.dir);
            a.free_at = Instant::now();
        }
        if let Some(why) = a.lost.get() {
            return Some((*why).to_string());
        }
        a.recorder.status().error
    }

    /// The take's meter for the status readout: the newest peak (decaying, as `refresh` keeps it)
    /// and whether the take has clipped, which latches until the take ends. `None` with no take.
    pub fn meter(&self) -> Option<(f32, bool)> {
        self.active.as_ref().map(|a| (a.peak, a.clipped))
    }
}
