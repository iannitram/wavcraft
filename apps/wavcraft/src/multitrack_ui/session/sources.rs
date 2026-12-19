//! Session metadata queries, mixdown input, track lookup, and clip source helpers on `MtView`.

use wavcraft_core::multitrack::soundcraft_model::{SourceId, TrackId};
use wavcraft_core::multitrack::{MtError, bits_of};

use super::super::state::MtView;

impl MtView {
    /// The session generation: it changes each time a session is loaded in place of another (f116, #979).
    pub fn session_gen(&self) -> u64 {
        self.session_gen
    }

    /// What Mixdown needs: the session and the options (`selected_only`: just the picked clips).
    pub fn mixdown_input(
        &self,
        selected_only: bool,
        normalize_db: Option<f32>,
    ) -> Result<(wavcraft_core::multitrack::soundcraft_model::Session, wavcraft_core::mixdown::MixdownOptions), MtError> {
        let mt = self.mt.as_ref().ok_or_else(|| MtError("no session: File > New > Multitrack Session first".into()))?;
        let only_clips = selected_only.then(|| self.sel_clips.clone());
        if selected_only && self.sel_clips.is_empty() {
            return Err(MtError("no clips are selected: click clips in the Multitrack editor first".into()));
        }
        Ok((mt.session.clone(), wavcraft_core::mixdown::MixdownOptions { only_clips, normalize_db, range: None, ..Default::default() }))
    }

    pub fn session_summary(&self) -> Option<(String, u32, u32)> {
        self.mt.as_ref().map(|mt| (mt.name().to_string(), mt.rate(), bits_of(mt.session.bit_depth)))
    }

    /// The source of clip `i` (1-based) on the track `key` names, its name and its audio as a
    /// float WAV's bytes: what the app needs to open it in the Waveform editor (f116).
    pub fn clip_source_wav(&self, track: TrackId, i: usize) -> Result<(SourceId, String, Vec<u8>), MtError> {
        let mt = self.mt.as_ref().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
        let (_, src) = mt.clip_source(track, i)?;
        Ok((src, mt.source_name(src), mt.source_wav(src)?))
    }

    /// Put edited audio back as `source` (see `Multitrack::replace_source_audio`).
    pub fn replace_source(
        &mut self,
        source: SourceId,
        audio: wavcraft_core::multitrack::ModelBuffer,
    ) -> Result<wavcraft_core::multitrack::SourceChange, MtError> {
        let out = self.mt.as_mut().ok_or_else(|| MtError("no session".into()))?.replace_source_audio(source, audio)?;
        self.peak_cache.remove(&source);
        Ok(out)
    }

    /// The track a control word names (name or position).
    pub fn find_track(&self, key: &str) -> Result<TrackId, MtError> {
        self.mt.as_ref().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?.find_track(key)
    }
}
