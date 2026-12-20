//! Multitrack playback transport engine and live-edit session signature tracking.

use std::sync::Arc;

use soundcraft_playback::Player as DevicePlayer;
use wavcraft_core::mtplay::{PlaybackSession, SilentPlayer};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{Bus, Source, SourceId, Track};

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
    pub(in super::super) fn tick(&mut self, end: i64) {
        if self.playing && (end <= 0 || self.position() >= end) {
            self.stop();
        }
    }
}
