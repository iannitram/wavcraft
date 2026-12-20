//! Recording session lifecycle: device/format selection, starting a take, and stopping it.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use wavcraft_core::record::{self, FakeInput, FakeSpec, MonitorRing, RecFormat, Recorder, Ring, Take};

use crate::rec_input::Lost;

use super::monitor::{Mon, MonStats, NullSink};
use super::{Active, Max, Recording, Source, open_error_text, record_dir};

impl Recording {
    pub fn is_active(&self) -> bool {
        self.active.is_some()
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
}
