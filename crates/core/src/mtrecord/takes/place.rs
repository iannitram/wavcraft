//! Audio placement, punch trimming, and playlist overlap splitting for recorded takes.

use std::path::Path;
use std::sync::Arc;

use soundcraft_audio_io::AudioBuffer as ModelBuffer;
use soundcraft_model::time::{Range, Samples};
use soundcraft_model::{Clip, ClipContent, ClipId, Playlist, Source, SourceAudio, SourceId, TrackId};

use crate::multitrack::{MAX_IMPORT_SAMPLES, MtError, Multitrack};

use super::super::err;
use super::super::punch::clip_in_punch;
use super::TakeInfo;

/// The part of `c` between timeline frames `from..to` (inside the clip), as a new clip: same
/// source with the offset moved on, fades kept only at the end that is still the clip's own.
/// `None` for content that has no source offset to move (MIDI), so the caller drops it.
///
/// The model's trims keep the gain envelope's value at the cut; the source offset is then set
/// from the stretch-scaled advance (#976).
fn cut_piece(c: &Clip, from: Samples, to: Samples, is_left: bool, mut new_id: impl FnMut() -> ClipId) -> Option<Clip> {
    let skip = from - c.start;
    let adv = if (c.stretch - 1.0).abs() < f64::EPSILON { skip } else { (skip as f64 * c.stretch).round() as Samples };
    let content = match &c.content {
        ClipContent::Audio { source, offset } => ClipContent::Audio { source: *source, offset: offset + adv },
        ClipContent::Video { source, offset } => ClipContent::Video { source: *source, offset: offset + adv },
        _ => return None,
    };
    let mut n = c.clone();
    n.id = new_id();
    // The fade on the cut side goes first, so the trims' fade clamp does not shrink the other one.
    if is_left {
        n.fade_out = Default::default();
    } else {
        n.fade_in = Default::default();
    }
    n.trim_start_to(from);
    n.trim_end_to(to);
    n.content = content;
    Some(n)
}

/// Sanitize a track name into a safe filename stem for generated take files.
pub(super) fn file_stem(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(60).collect();
    if s.is_empty() { "track".into() } else { s }
}

impl Multitrack {
    /// Insert decoded take audio into the session pool and place its clip on the target track.
    pub(super) fn place_take_audio(
        &mut self,
        track: TrackId,
        start: Samples,
        path: &Path,
        audio: ModelBuffer,
        (rate, name): (u32, &str),
        punch: Option<Range>,
    ) -> Result<TakeInfo, MtError> {
        let frames = audio.frames();
        if frames == 0 {
            return err("the take is empty");
        }
        if audio.sample_rate != rate {
            return err(format!("the take is {} Hz and the session {rate} Hz", audio.sample_rate));
        }
        if frames as u64 * audio.num_channels() as u64 > MAX_IMPORT_SAMPLES {
            return err("the take is too long to hold in memory as a clip (issue #302)");
        }
        let number = self.takes.iter().filter(|k| k.track == track).map(|k| k.number).max().unwrap_or(0) + 1;
        let Some((start, offset, length)) = clip_in_punch(start, frames as i64, punch) else {
            return err("the take never reached the punch range, so nothing was placed");
        };
        let range = Range::new(start, start + length);
        let source = SourceId(self.session.alloc());
        let channels = u16::try_from(audio.num_channels()).unwrap_or(u16::MAX);
        let label = format!("{name} take {number:02}");
        self.session.sources.push(Source {
            id: source,
            name: label.clone(),
            path: path.to_string_lossy().into_owned(),
            channels,
            frames: frames as u64,
            sample_rate: rate,
            format: soundcraft_audio_io::FileFormat::Wav,
            time_reference: 0,
            unsaved: true,
        });
        self.session.pool.insert(source, Arc::new(SourceAudio::new(audio)));
        let clip_id = self.session.new_clip_id();
        let clip = Clip::audio(clip_id, label, source, offset, start, length);
        let active_clips: Vec<Clip> = match self.session.track(track).and_then(|t| t.playlist()) {
            Some(p) => p.clips.clone(),
            None => Vec::new(),
        };
        let overlaps = active_clips.iter().any(|c| c.range().overlaps(&range));
        // The new playlist keeps what the take does not cover: a clip the take covers only in
        // part is trimmed (or split in two when the take sits inside it), never dropped whole.
        // Works on the punch-clipped start/length, so a punched take keeps the same parts.
        let mut kept: Vec<Clip> = Vec::new();
        if overlaps {
            for c in &active_clips {
                if !c.range().overlaps(&range) {
                    kept.push(c.clone());
                    continue;
                }
                let (cs, ce) = (c.start, c.start + c.length);
                if cs < start
                    && let Some(left) = cut_piece(c, cs, start, true, || self.session.new_clip_id())
                {
                    kept.push(left);
                }
                if ce > start + length
                    && let Some(right) = cut_piece(c, start + length, ce, false, || self.session.new_clip_id())
                {
                    kept.push(right);
                }
            }
        }
        let Some(t) = self.session.track_mut(track) else { return err("no such track") };
        let playlist = if overlaps || t.playlists.is_empty() {
            let mut pl = Playlist::new(format!("{name}.take{number:02}"));
            pl.clips = kept;
            pl.clips.push(clip);
            pl.sort();
            t.playlists.push(pl);
            t.active_playlist = t.playlists.len() - 1;
            t.active_playlist
        } else {
            if let Some(pl) = t.playlist_mut() {
                pl.clips.push(clip);
                pl.sort();
            }
            t.active_playlist
        };
        let info = TakeInfo { track, number, start, length, path: path.to_path_buf(), playlist, clip: clip_id };
        self.takes.push(info.clone());
        Ok(info)
    }
}
