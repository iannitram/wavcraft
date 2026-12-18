//! Multitrack playback transport, recording helpers, timecode formatting, and view zoom/transport methods.

use std::sync::Arc;

use soundcraft_playback::Player as DevicePlayer;
use wavcraft_core::mtplay::{PlaybackSession, SilentPlayer};
use wavcraft_core::mtrecord::{FAKE_CHANNELS, Recorder};
use wavcraft_core::multitrack::soundcraft_model::{Bus, Source, SourceId, Track, TrackId};
use wavcraft_core::multitrack::{MtError, Multitrack};

use super::state::{MtView, note};

pub(super) fn format_mt_time(secs: f64) -> String {
    let s = secs.max(0.0);
    let mins = (s / 60.0).floor() as u64;
    let rem = s - (mins as f64) * 60.0;
    format!("{mins}:{rem:02.0}")
}

pub(super) fn format_mt_timecode(secs: f64) -> String {
    let s = secs.max(0.0);
    let mins = (s / 60.0).floor() as u64;
    let rem = s - (mins as f64) * 60.0;
    format!("{mins}:{rem:06.3}")
}

/// Lightweight structural signature of the session (excluding raw audio bytes) so live playback
/// detects any edit (move, trim, split, delete, mute/solo/vol/pan, inserts, source swap) in
/// microseconds without cloning or hashing sample buffers.
#[derive(Clone, PartialEq)]
struct LiveSig {
    tracks: Vec<Track>,
    busses: Vec<Bus>,
    sources: Vec<Source>,
    edit_values: std::collections::BTreeMap<String, f64>,
    pool_ptrs: Vec<(SourceId, usize)>,
}

impl LiveSig {
    fn of(mt: &Multitrack) -> Self {
        let mut pool_ptrs: Vec<(SourceId, usize)> =
            mt.session.pool.ids().filter_map(|id| mt.session.pool.get(id).map(|a| (id, Arc::as_ptr(a) as usize))).collect();
        pool_ptrs.sort_by_key(|(id, _)| id.0);
        Self {
            tracks: mt.session.tracks.clone(),
            busses: mt.session.busses.clone(),
            sources: mt.session.sources.clone(),
            edit_values: mt.session.edit.values.clone(),
            pool_ptrs,
        }
    }
}

/// The session's transport (f114): a device player, or the silent clock under `WAVCRAFT_NO_AUDIO=1`.
/// Only output is ever opened; no input device.
#[derive(Default)]
pub struct Transport {
    device: Option<DevicePlayer>,
    silent: Option<SilentPlayer>,
    snapshot: Option<Arc<PlaybackSession>>,
    last_sig: Option<LiveSig>,
    playing: bool,
}

impl Transport {
    fn no_audio() -> bool {
        std::env::var_os("WAVCRAFT_NO_AUDIO").is_some_and(|v| v == "1")
    }

    /// Snapshot the session and play it from `from` (session frames).
    pub fn play(&mut self, mt: &Multitrack, from: i64) {
        self.stop();
        let ps = Arc::new(PlaybackSession::new(mt));
        if Self::no_audio() {
            match &self.silent {
                Some(p) => p.set_session(Arc::clone(&ps)),
                None => self.silent = Some(SilentPlayer::new(Arc::clone(&ps))),
            }
            if let Some(p) = &self.silent {
                p.play(from);
            }
        } else {
            let p = DevicePlayer::new(Arc::clone(&ps.session));
            p.play(from, None, None);
            self.device = Some(p);
        }
        self.last_sig = Some(LiveSig::of(mt));
        self.snapshot = Some(ps);
        self.playing = true;
    }

    /// Hot-swap the playing session whenever any track, clip, mixer control, or insert changed
    /// so edits take effect immediately during live playback without restarting the playhead.
    pub fn sync_live(&mut self, mt: &Multitrack) {
        if !self.playing {
            return;
        }
        if let Some(p) = &self.device {
            let _ = p.idle();
        }
        let sig = LiveSig::of(mt);
        if self.last_sig.as_ref() == Some(&sig) {
            return;
        }
        let ps = Arc::new(PlaybackSession::new_reusing(mt, self.snapshot.as_deref()));
        if Self::no_audio() {
            if let Some(p) = &self.silent {
                p.update_session(Arc::clone(&ps));
            }
        } else if let Some(p) = &self.device {
            p.update_session(Arc::clone(&ps.session));
        }
        self.snapshot = Some(ps);
        self.last_sig = Some(sig);
    }

    pub fn stop(&mut self) {
        if let Some(p) = &self.silent {
            p.stop();
        }
        if let Some(p) = self.device.take() {
            p.stop();
        }
        self.last_sig = None;
        self.playing = false;
    }

    /// The playhead, in session frames.
    pub fn position(&self) -> i64 {
        match (&self.silent, &self.device) {
            (Some(p), _) if Self::no_audio() => p.position(),
            (_, Some(p)) => p.position(),
            _ => 0,
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn underruns(&self) -> u64 {
        self.snapshot.as_ref().map_or(0, |s| s.underruns())
    }

    /// Stops at the end of the content; call every frame.
    pub(super) fn tick(&mut self, end: i64) {
        if self.playing && (end <= 0 || self.position() >= end) {
            self.stop();
        }
    }
}

pub(super) fn t_armed(mt: &Multitrack, id: TrackId) -> bool {
    mt.session.track(id).is_some_and(|t| t.mixer.record_arm)
}

/// Start recording the armed tracks at `at` seconds, with the session playing from there when
/// it has anything to play (overdub, C038).
pub(super) fn start_recording(
    rec: &mut Option<Recorder>,
    mt: &Multitrack,
    transport: &mut Transport,
    dir: &std::path::Path,
    at: f64,
) -> Result<(), MtError> {
    if rec.is_some() {
        return Err(MtError("already recording".into()));
    }
    let start = mt.session.sample_rate.samples(at);
    let plans = mt.plan_takes(dir, FAKE_CHANNELS);
    let mut r = Recorder::start(plans, mt.rate(), start)?;
    r.punch = mt.punch.active();
    if mt.session.content_end() > start {
        transport.play(mt, start);
    }
    *rec = Some(r);
    Ok(())
}

/// Stop recording and place every take whose file holds audio. A track that failed does not
/// stop the others: returns how many were placed and one message per problem.
pub(super) fn stop_recording(rec: &mut Option<Recorder>, mt: &mut Multitrack, transport: &mut Transport) -> Result<(usize, Vec<String>), MtError> {
    let r = rec.take().ok_or_else(|| MtError("not recording".into()))?;
    let (start, punch) = (r.start, r.punch);
    transport.stop();
    let report = r.stop()?;
    let mut failures = report.failures;
    let mut placed = 0;
    for w in report.written.into_iter().filter(|w| w.frames > 0) {
        match mt.place_take_in(w.track, start, &w.path, punch) {
            Ok(_) => placed += 1,
            Err(e) => failures.push(format!("{e} (the file is kept)")),
        }
    }
    Ok((placed, failures))
}

/// The message for a stop: `Ok` when nothing went wrong, else every problem and the count placed.
pub(super) fn stop_result(placed: usize, failures: &[String]) -> Result<usize, MtError> {
    if failures.is_empty() { Ok(placed) } else { Err(MtError(format!("placed {placed} take(s); problems: {}", failures.join("; ")))) }
}

impl MtView {
    /// Hot-swap the playing session snapshot immediately if Multitrack playback is active and
    /// anything in the session changed.
    pub fn sync_live_playback(&mut self) {
        if let Some(mt) = &self.mt {
            self.transport.sync_live(mt);
        }
    }

    pub fn is_playing(&self) -> bool {
        self.transport.is_playing()
    }

    pub fn is_recording(&self) -> bool {
        self.recorder.is_some()
    }

    pub fn playhead_secs(&self) -> f64 {
        let Some(mt) = &self.mt else { return 0.0 };
        if self.transport.is_playing() { self.transport.position() as f64 / f64::from(mt.rate().max(1)) } else { mt.playhead_seconds() }
    }

    pub fn timecode_text(&self) -> String {
        format_mt_timecode(self.playhead_secs())
    }

    pub fn toggle_play(&mut self) {
        let Some(mt) = &mut self.mt else { return };
        if self.transport.is_playing() {
            let at = self.transport.position() as f64 / f64::from(mt.rate().max(1));
            self.transport.stop();
            let _ = mt.set_playhead(at);
        } else if mt.session.content_end() > 0 {
            let start = mt.session.edit.playhead.max(0);
            let end = mt.session.content_end();
            self.transport.play(mt, if start < end { start } else { 0 });
        }
    }

    pub fn stop(&mut self) {
        if self.recorder.is_some() {
            self.toggle_record();
            return;
        }
        self.transport.stop();
    }

    pub fn toggle_record(&mut self) {
        let Some(mt) = &mut self.mt else { return };
        let mut failure = None;
        if self.recorder.is_some() {
            note(&mut failure, stop_recording(&mut self.recorder, mt, &mut self.transport).and_then(|(n, f)| stop_result(n, &f)).map(|_| ()));
        } else {
            let at = mt.playhead_seconds();
            note(&mut failure, start_recording(&mut self.recorder, mt, &mut self.transport, &self.take_dir, at));
        }
        if failure.is_some() {
            self.message = failure;
        }
    }

    pub fn go_start(&mut self) {
        if let Some(mt) = &mut self.mt {
            let _ = mt.set_playhead(0.0);
        }
        self.scroll_x = 0.0;
    }

    pub fn go_end(&mut self) {
        if let Some(mt) = &mut self.mt {
            let end = mt.end_seconds();
            let _ = mt.set_playhead(end);
        }
    }

    pub fn zoom_in(&mut self) {
        self.px_per_sec = (self.px_per_sec * 1.4).clamp(4.0, 600.0);
    }

    pub fn zoom_out(&mut self) {
        self.px_per_sec = (self.px_per_sec / 1.4).clamp(4.0, 600.0);
    }

    pub fn zoom_fit(&mut self) {
        if let Some(mt) = &self.mt {
            let total = (mt.end_seconds() + 10.0).max(30.0) as f32;
            let lane_w = self.last_lane_width.max(200.0);
            self.px_per_sec = (lane_w / total).clamp(4.0, 600.0);
            self.scroll_x = 0.0;
        }
    }

    pub fn selection_and_view_secs(&self) -> (Option<(f64, f64)>, (f64, f64)) {
        let Some(mt) = &self.mt else { return (None, (0.0, 0.0)) };
        let v0 = f64::from((self.scroll_x / self.px_per_sec.max(1.0)).max(0.0));
        let v1 = v0 + f64::from(self.last_lane_width.max(1.0) / self.px_per_sec.max(1.0));
        (mt.selection_seconds(), (v0, v1))
    }
}
