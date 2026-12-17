//! Video track types and [`Multitrack`] video-clip operations.

use soundcraft_model::{ChannelFormat, Clip, ClipId, SourceId, TrackId, TrackKind, VideoSource};

use super::{MtError, Multitrack, clean_name, err};

/// What a movie file is, as probed by the app (the decoder lives in the app crate).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoMeta {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub duration: f64,
    pub codec: String,
}

/// The picture a session time calls for: which movie file, and the time in that movie.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoShot {
    pub path: String,
    pub movie_secs: f64,
    pub clip: String,
}

impl Multitrack {
    /// Add a Video track (it holds movie clips; the picture only, no audio).
    pub fn add_video_track(&mut self, name: Option<&str>) -> Result<TrackId, MtError> {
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
        Ok(self.session.add_track(TrackKind::Video, ChannelFormat::Mono, name.as_deref()))
    }

    /// Put a movie on a Video track as a clip at `at_seconds`, as long as its picture. The
    /// movie is referenced by `path`, never copied or loaded.
    pub fn add_clip_video(&mut self, track: TrackId, path: &str, meta: &VideoMeta, at_seconds: f64) -> Result<ClipId, MtError> {
        match self.session.track(track) {
            None => return err("no such track"),
            Some(t) if t.kind != TrackKind::Video => return err("a movie goes on a Video track: TRACK add video"),
            Some(_) => {}
        }
        if !at_seconds.is_finite() || at_seconds < 0.0 {
            return err("a clip's position is a number of seconds, 0 or more");
        }
        if !meta.duration.is_finite() || meta.duration <= 0.0 {
            return err("the movie has no picture length");
        }
        let at = self.session.sample_rate.samples(at_seconds);
        let length = self.session.sample_rate.samples(meta.duration).max(1);
        let name = std::path::Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("Video").to_string();
        let file = std::path::Path::new(path).file_name().and_then(|s| s.to_str()).unwrap_or("movie").to_string();
        let source = SourceId(self.session.alloc());
        self.session.videos.push(VideoSource {
            id: source,
            name: file,
            path: path.to_string(),
            width: meta.width,
            height: meta.height,
            frame_rate: meta.fps,
            duration: meta.duration,
            codec: meta.codec.clone(),
            offline: None,
        });
        let id = self.session.new_clip_id();
        let clip = Clip::video(id, name, source, 0, at, length);
        if let Some(pl) = self.session.track_mut(track).and_then(|t| t.playlist_mut()) {
            pl.clips.push(clip);
            pl.sort();
        }
        Ok(id)
    }

    /// Whether any Video track holds a clip.
    pub fn has_video(&self) -> bool {
        self.session.tracks.iter().any(|t| t.kind == TrackKind::Video && !t.clips().is_empty())
    }

    /// The picture at `session_secs`: the first Video track (in track order) with an unmuted
    /// clip under that time, and within it the later clip when two overlap. `movie_secs` is the
    /// time into the movie (the clip's offset counts), so a clip placed at 1.0 s shows the
    /// movie's first frame at session time 1.0.
    pub fn video_at(&self, session_secs: f64) -> Option<VideoShot> {
        if !session_secs.is_finite() || session_secs < 0.0 {
            return None;
        }
        let rate = self.session.sample_rate;
        let t = rate.samples(session_secs);
        for track in self.session.tracks.iter().filter(|t| t.kind == TrackKind::Video && !t.mixer.mute) {
            let hit = track.clips().iter().rev().find(|c| !c.muted && c.is_video() && c.start <= t && t < c.end());
            if let Some(c) = hit {
                let Some(v) = c.video_source().and_then(|id| self.session.video(id)) else { continue };
                if v.offline.is_some() {
                    continue;
                }
                let into = t - c.start + c.source_offset();
                return Some(VideoShot { path: v.path.clone(), movie_secs: rate.seconds(into), clip: c.name.clone() });
            }
        }
        None
    }
}
