use std::path::{Path, PathBuf};
use std::sync::Arc;

use soundcraft_audio_io::AudioBuffer as ModelBuffer;
use soundcraft_model::time::{Range, Samples};
use soundcraft_model::{Clip, ClipContent, ClipId, Playlist, Route, Source, SourceAudio, SourceId, TrackId, TrackKind};

use crate::multitrack::{MAX_IMPORT_FILE_BYTES, MAX_IMPORT_SAMPLES, MtError, Multitrack};

use super::err;
use super::punch::clip_in_punch;
use super::recorder::{FAKE_CHANNELS, fake_input};

/// A track's input route as text: "In 3", "In 3-4", or "" (none).
pub fn input_label(r: &Route) -> String {
    match r {
        Route::Hardware(h) => h.clone(),
        _ => String::new(),
    }
}

/// The first input channel (0-based) a route names, 0 when it names none.
pub fn first_input(r: &Route) -> usize {
    match r {
        Route::Hardware(h) => {
            h.trim_start_matches("In ").split(['-', ' ']).next().and_then(|n| n.parse::<usize>().ok()).map_or(0, |n| n.saturating_sub(1))
        }
        _ => 0,
    }
}

/// One placed take.
#[derive(Debug, Clone, PartialEq)]
pub struct TakeInfo {
    pub track: TrackId,
    /// 1, 2, 3 ... per track.
    pub number: u32,
    pub start: Samples,
    pub length: Samples,
    pub path: PathBuf,
    /// The track's playlist the take's clip is on.
    pub playlist: usize,
    pub clip: ClipId,
}

/// What one armed track will record: its input channels (0-based) and its take file.
#[derive(Debug, Clone, PartialEq)]
pub struct TakePlan {
    pub track: TrackId,
    pub inputs: Vec<usize>,
    pub path: PathBuf,
}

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

fn file_stem(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(60).collect();
    if s.is_empty() { "track".into() } else { s }
}

impl Multitrack {
    /// Arm a track for recording, on input channel `input` (1-based, as the interface labels
    /// it; a track of n channels takes `input` and the next n-1). `None` keeps the route it has
    /// (channel 1 when it has none).
    pub fn arm_track(&mut self, id: TrackId, input: Option<usize>) -> Result<(), MtError> {
        let Some(t) = self.session.track_mut(id) else { return err("no such track") };
        if t.kind != TrackKind::Audio {
            return err("only an audio track can be armed");
        }
        let ch = match input {
            Some(0) => return err("input channels count from 1"),
            Some(n) if n > FAKE_CHANNELS && fake_input() => return err(format!("the fake input has {FAKE_CHANNELS} channels, not {n}")),
            Some(n) => n,
            None => first_input(&t.mixer.input) + 1,
        };
        let n = t.channels();
        t.mixer.input = Route::Hardware(if n >= 2 { format!("In {ch}-{}", ch.saturating_add(n - 1)) } else { format!("In {ch}") });
        t.mixer.record_arm = true;
        Ok(())
    }

    pub fn disarm_track(&mut self, id: TrackId) -> Result<(), MtError> {
        let Some(t) = self.session.track_mut(id) else { return err("no such track") };
        t.mixer.record_arm = false;
        Ok(())
    }

    /// The armed audio tracks with their input channels (wrapped to `input_channels`) and a new
    /// take file `<track>_take<NN>.wav` in `dir`, a name no file and no other plan has.
    pub fn plan_takes(&self, dir: &Path, input_channels: usize) -> Vec<TakePlan> {
        let mut taken: Vec<PathBuf> = Vec::new();
        self.session
            .tracks
            .iter()
            .filter(|t| t.mixer.record_arm && t.kind == TrackKind::Audio && !t.inactive)
            .map(|t| {
                let first = first_input(&t.mixer.input);
                let inputs = (0..t.channels()).map(|k| (first + k) % input_channels.max(1)).collect();
                let stem = file_stem(&t.name);
                let mut n = self.takes.iter().filter(|k| k.track == t.id).map(|k| k.number).max().unwrap_or(0) + 1;
                let path = loop {
                    let p = dir.join(format!("{stem}_take{n:02}.wav"));
                    if !p.exists() && !taken.iter().any(|q| q.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy())) {
                        break p;
                    }
                    n += 1;
                };
                taken.push(path.clone());
                TakePlan { track: t.id, inputs, path }
            })
            .collect()
    }

    /// Place a recorded take file on `track` as a clip at `start` (session frames). When the
    /// range already holds clips on the track's active playlist, the take goes on a new
    /// playlist (a copy of the active one without the clips it overlaps, plus the take) that
    /// becomes the active one: the newest take is on top. Returns the placed take.
    pub fn place_take(&mut self, track: TrackId, start: Samples, path: &Path) -> Result<TakeInfo, MtError> {
        self.place_take_in(track, start, path, None)
    }

    /// [`Multitrack::place_take`] with the take cut to `punch` (f126): only the part inside the
    /// range becomes a clip (the file keeps everything recorded), and it replaces only that range.
    /// Rejects take files larger than [`MAX_IMPORT_FILE_BYTES`].
    pub fn place_take_in(&mut self, track: TrackId, start: Samples, path: &Path, punch: Option<Range>) -> Result<TakeInfo, MtError> {
        let (rate, name) = match self.session.track(track) {
            Some(t) => (self.session.sample_rate.hz(), t.name.clone()),
            None => return err("no such track"),
        };
        let meta = std::fs::metadata(path).map_err(|e| MtError(format!("cannot read the take {}: {e}", path.display())))?;
        if meta.len() > MAX_IMPORT_FILE_BYTES {
            return err(format!("the take {} is {} bytes, over the {MAX_IMPORT_FILE_BYTES}-byte limit", path.display(), meta.len()));
        }
        let bytes = std::fs::read(path).map_err(|e| MtError(format!("cannot read the take {}: {e}", path.display())))?;
        let (_, audio) = soundcraft_audio_io::decode(&bytes, path.extension().and_then(|e| e.to_str()))
            .map_err(|e| MtError(format!("cannot decode the take {}: {e}", path.display())))?;
        drop(bytes);
        self.place_take_audio(track, start, path, audio, (rate, &name), punch)
    }

    fn place_take_audio(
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
