//! Track arming, take planning, and take placement helpers for multitrack recording.

mod place;

use std::path::{Path, PathBuf};

use soundcraft_model::time::{Range, Samples};
use soundcraft_model::{ClipId, Route, TrackId, TrackKind};

use crate::multitrack::{MAX_IMPORT_FILE_BYTES, MtError, Multitrack};

use super::err;
use super::recorder::{FAKE_CHANNELS, fake_input};
use place::file_stem;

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

    /// Disarm a track for recording.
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
}
