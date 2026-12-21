//! Audio track creation, lookup, format updates, renaming, and removal on [`super::Multitrack`].

use soundcraft_model::{ChannelFormat, Clip, ClipId, SourceId, TrackId, TrackKind};

use super::{MtError, Multitrack, TRACK_FORMATS, clean_name, err};

impl Multitrack {
    /// Add a stereo (`channels` 2) or mono (1) audio track; `None` names it "Audio 1", "Audio 2"…
    pub fn add_track(&mut self, name: Option<&str>, channels: usize) -> Result<TrackId, MtError> {
        let format = match channels {
            1 => ChannelFormat::Mono,
            2 => ChannelFormat::Stereo,
            6 => ChannelFormat::Surround51,
            n => return err(format!("an audio track here has 1, 2 or 6 channels (mono, stereo, 5.1), not {n}")),
        };
        self.add_track_format(name, format)
    }

    /// Add an audio track of a chosen format (mono, stereo or 5.1; f115, C098).
    pub fn add_track_format(&mut self, name: Option<&str>, format: ChannelFormat) -> Result<TrackId, MtError> {
        if !TRACK_FORMATS.contains(&format) {
            return err(format!("an audio track here is mono, stereo or 5.1, not {}", format.label()));
        }
        let name = match name {
            Some(n) => {
                let n = clean_name(n)?;
                if self.session.tracks.iter().any(|t| t.name.eq_ignore_ascii_case(&n)) {
                    return err(format!("there is already a track named {n:?}"));
                }
                Some(n)
            }
            None => None,
        };
        Ok(self.session.add_track(TrackKind::Audio, format, name.as_deref()))
    }

    /// A track by name (any case) or by 1-based position among the audio tracks ("2", or "#2").
    pub fn find_track(&self, key: &str) -> Result<TrackId, MtError> {
        let ids = self.track_ids();
        if let Some(t) =
            self.session.tracks.iter().find(|t| matches!(t.kind, TrackKind::Audio | TrackKind::Video) && t.name.eq_ignore_ascii_case(key))
        {
            return Ok(t.id);
        }
        if let Ok(n) = key.trim_start_matches('#').parse::<usize>()
            && n >= 1
            && let Some(id) = ids.get(n - 1)
        {
            return Ok(*id);
        }
        err(format!("no track {key:?}"))
    }

    /// Remove a track with its clips; sources no clip uses any more are dropped with it.
    pub fn remove_track(&mut self, id: TrackId) -> Result<(), MtError> {
        let Some(i) = self.session.track_index(id) else { return err("no such track") };
        let used: Vec<SourceId> = self.session.tracks[i].playlists.iter().flat_map(|p| p.clips.iter().filter_map(Clip::source)).collect();
        let gone: Vec<ClipId> = self.session.tracks[i].playlists.iter().flat_map(|p| p.clips.iter().map(|c| c.id)).collect();
        for c in &gone {
            self.clip_types.remove(c);
        }
        self.session.tracks.remove(i);
        self.takes.retain(|k| k.track != id);
        for c in gone {
            self.tempo_meta.remove(&c);
        }
        for s in used {
            if self.session.clips_using(s).next().is_none() {
                self.session.sources.retain(|x| x.id != s);
                self.session.pool.remove(s);
            }
        }
        Ok(())
    }

    /// Change a track's format. Refused while the track has clips (their audio has the old count).
    pub fn set_track_format(&mut self, id: TrackId, format: ChannelFormat) -> Result<(), MtError> {
        if !TRACK_FORMATS.contains(&format) {
            return err(format!("an audio track here is mono, stereo or 5.1, not {}", format.label()));
        }
        let Some(t) = self.session.track_mut(id) else { return err("no such track") };
        let clips: usize = t.playlists.iter().map(|p| p.clips.len()).sum();
        if clips > 0 {
            return err(format!(
                "track {:?} has {clips} clip(s); remove them before changing its format from {} to {}",
                t.name,
                t.format.label(),
                format.label()
            ));
        }
        t.format = format;
        Ok(())
    }

    /// Rename an existing track, requiring a non-empty unique name (case-insensitive).
    pub fn rename_track(&mut self, id: TrackId, name: &str) -> Result<(), MtError> {
        let name = clean_name(name)?;
        if self.session.tracks.iter().any(|t| t.id != id && t.name.eq_ignore_ascii_case(&name)) {
            return err(format!("there is already a track named {name:?}"));
        }
        let Some(t) = self.session.track_mut(id) else { return err("no such track") };
        t.name = name;
        Ok(())
    }
}
