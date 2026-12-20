//! Playback session snapshot with read-ahead source wrapping and worker reuse.

use std::collections::HashMap;
use std::sync::Arc;

use soundcraft_mix::{DEFAULT_RING_FRAMES, ReadAheadSource};
use soundcraft_model::{SampleSource, Session, SourceAudio, SourceId};

use super::render::apply_master_mute;
use crate::multitrack::Multitrack;
use crate::multitrack::clip_ops::{needs_render_prep, prepare_render_session};

/// The session as the audio thread plays it, with the read-ahead sources it holds.
pub struct PlaybackSession {
    pub session: Arc<Session>,
    pub(super) readers: HashMap<SourceId, (Option<Arc<SourceAudio>>, Arc<ReadAheadSource>)>,
}

impl PlaybackSession {
    /// A snapshot of `mt` with every audio source behind a `ReadAheadSource`.
    pub fn new(mt: &Multitrack) -> PlaybackSession {
        PlaybackSession::new_reusing(mt, None)
    }

    /// Like [`PlaybackSession::new`], reusing existing [`ReadAheadSource`] workers from `prev` for
    /// unchanged audio buffers so live playback hot-swaps spawn zero new threads during edits.
    pub fn new_reusing(mt: &Multitrack, prev: Option<&PlaybackSession>) -> PlaybackSession {
        let mut session = mt.session.clone();
        if needs_render_prep(&session) {
            prepare_render_session(&mut session);
        }
        apply_master_mute(&mut session);
        let mut readers = HashMap::new();
        let ids: Vec<_> = session.pool.ids().collect();
        for id in ids {
            let ram = session.pool.get(id).cloned();
            // Pointer equality on `Arc<SourceAudio>` detects unchanged buffers so live edits avoid respawning worker threads.
            let reused = prev.and_then(|p| p.readers.get(&id)).and_then(|(old_ram, ra)| match (&ram, old_ram) {
                (Some(a), Some(b)) if Arc::ptr_eq(a, b) => Some(Arc::clone(ra)),
                _ => None,
            });
            if let Some(ra) = reused {
                session.pool.insert_stream(id, Arc::clone(&ra) as Arc<dyn SampleSource>);
                readers.insert(id, (ram, ra));
            } else if let Some(src) = session.pool.get_source(id) {
                let ra = Arc::new(ReadAheadSource::new(src, DEFAULT_RING_FRAMES));
                session.pool.insert_stream(id, Arc::clone(&ra) as Arc<dyn SampleSource>);
                readers.insert(id, (ram, ra));
            }
        }
        PlaybackSession { session: Arc::new(session), readers }
    }

    /// Audio-thread reads that came up short, over all sources.
    pub fn underruns(&self) -> u64 {
        self.readers.values().map(|(_, r)| r.underruns()).sum()
    }

    /// The session's rate in Hz.
    pub fn rate(&self) -> u32 {
        self.session.sample_rate.hz()
    }
}
