//! Track list editing, timeline calculation, validation warnings, and CUE sheet formatting.

use super::CdTrack;
use super::{CdError, CdLayout, FIRST_PAUSE_SECS, FRAMES_PER_SEC, MAX_PAUSE_SECS, Place, err, format_msf, isrc_normalize, isrc_valid, pause_frames};
use crate::doc::DocState;
use std::sync::Arc;

impl CdLayout {
    /// Add a track at the end; its pause is 2 s for the first track, 0 for the others. Returns
    /// its index.
    pub fn add(&mut self, source: Arc<DocState>, name: &str) -> usize {
        let pause_secs = if self.tracks.is_empty() { FIRST_PAUSE_SECS } else { 0.0 };
        self.tracks.push(CdTrack {
            source,
            name: name.to_string(),
            pause_secs,
            title: name.to_string(),
            performer: String::new(),
            isrc: String::new(),
        });
        self.tracks.len() - 1
    }

    /// Remove track `i` from the layout.
    pub fn remove(&mut self, i: usize) -> Result<(), CdError> {
        if i >= self.tracks.len() {
            return err(format!("no track {}", i + 1));
        }
        self.tracks.remove(i);
        Ok(())
    }

    /// Move track `from` so it ends up at index `to`.
    pub fn move_track(&mut self, from: usize, to: usize) -> Result<(), CdError> {
        if from >= self.tracks.len() || to >= self.tracks.len() {
            return err("no such track");
        }
        let t = self.tracks.remove(from);
        self.tracks.insert(to, t);
        Ok(())
    }

    /// Set the pre-track pause for track `i` in seconds.
    pub fn set_pause(&mut self, i: usize, secs: f64) -> Result<(), CdError> {
        if !secs.is_finite() || !(0.0..=MAX_PAUSE_SECS).contains(&secs) {
            return err(format!("a pause is 0 to {MAX_PAUSE_SECS} seconds"));
        }
        self.tracks.get_mut(i).ok_or_else(|| CdError(format!("no track {}", i + 1)))?.pause_secs = secs;
        Ok(())
    }

    /// Set `title`, `performer` or `isrc` (an ISRC is checked and stored without hyphens in
    /// capitals; empty clears it).
    pub fn set_meta(&mut self, i: usize, key: &str, value: &str) -> Result<(), CdError> {
        let t = self.tracks.get_mut(i).ok_or_else(|| CdError(format!("no track {}", i + 1)))?;
        match key {
            "title" => t.title = value.to_string(),
            "performer" => t.performer = value.to_string(),
            "isrc" if value.is_empty() => t.isrc.clear(),
            "isrc" => {
                t.isrc = isrc_normalize(value).ok_or_else(|| {
                    CdError(format!("{value:?} is not an ISRC: 2 letters, 3 letters or digits, 2 digits, 5 digits (US-ABC-24-00001)"))
                })?;
            }
            _ => return err("the fields are title, performer and isrc"),
        }
        Ok(())
    }

    /// Every track's place on the disc.
    pub fn timeline(&self) -> Vec<Place> {
        let mut at = 0;
        self.tracks
            .iter()
            .map(|t| {
                let pause = pause_frames(t.pause_secs);
                let frames = t.cd_frames();
                let place = Place { index00: (pause > 0).then_some(at), index01: at + pause, frames };
                at += pause + frames;
                place
            })
            .collect()
    }

    /// The whole disc in CD frames.
    pub fn total_frames(&self) -> u64 {
        self.timeline().last().map_or(0, |p| p.index01 + p.frames)
    }

    /// Total disc length in seconds.
    pub fn total_secs(&self) -> f64 {
        self.total_frames() as f64 / FRAMES_PER_SEC as f64
    }

    /// Total time against the limit: frames over (positive) or room left (`None` when over).
    pub fn over_limit(&self) -> bool {
        self.total_frames() > self.limit.frames()
    }

    /// Things the owner should know before exporting, one line each.
    pub fn warnings(&self) -> Vec<String> {
        let mut w = Vec::new();
        for (i, t) in self.tracks.iter().enumerate() {
            if let Some(c) = t.conversion() {
                w.push(format!("Track {} ({}) is converted on export: {c}.", i + 1, t.name));
            }
            if !t.isrc.is_empty() && !isrc_valid(&t.isrc) {
                w.push(format!("Track {} has an invalid ISRC.", i + 1));
            }
        }
        if self.over_limit() {
            w.push(format!(
                "The disc is {} long, over the {}-minute limit ({}).",
                format_msf(self.total_frames()),
                self.limit.minutes(),
                format_msf(self.limit.frames())
            ));
        }
        w
    }

    /// The CUE sheet for a WAV called `wav_name`. Refused with an invalid ISRC or no tracks.
    pub fn cue_sheet(&self, wav_name: &str) -> Result<String, CdError> {
        if self.tracks.is_empty() {
            return err("the layout has no tracks");
        }
        let q = |s: &str| s.replace('"', "'").replace(['\r', '\n'], " ");
        let mut out = format!("FILE \"{}\" WAVE\n", q(wav_name));
        for (i, (t, p)) in self.tracks.iter().zip(self.timeline()).enumerate() {
            out.push_str(&format!("  TRACK {:02} AUDIO\n", i + 1));
            if !t.title.is_empty() {
                out.push_str(&format!("    TITLE \"{}\"\n", q(&t.title)));
            }
            if !t.performer.is_empty() {
                out.push_str(&format!("    PERFORMER \"{}\"\n", q(&t.performer)));
            }
            if !t.isrc.is_empty() {
                let isrc = isrc_normalize(&t.isrc).ok_or_else(|| CdError(format!("track {} has an invalid ISRC ({})", i + 1, t.isrc)))?;
                out.push_str(&format!("    ISRC {isrc}\n"));
            }
            if let Some(a) = p.index00 {
                out.push_str(&format!("    INDEX 00 {}\n", format_msf(a)));
            }
            out.push_str(&format!("    INDEX 01 {}\n", format_msf(p.index01)));
        }
        Ok(out)
    }
}
