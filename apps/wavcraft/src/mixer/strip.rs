//! Strip state, `MIXER set` command parsing, dB formatting, and session strip helpers.

use soundcraft_model::{Session, TrackId, TrackKind, fader_db_to_pos, fader_pos_to_db};

/// One strip's settings as the control channel and the tests see them.
#[derive(Debug, Clone, PartialEq)]
pub struct StripState {
    pub name: String,
    pub volume_db: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    /// Not silenced by a mute, or by another track's solo.
    pub audible: bool,
    /// Peak of the strip's loudest channel, dB (floor at `-144`).
    pub peak_db: f32,
}

/// What `MIXER set` changes; `None` leaves a setting alone.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SetCmd {
    pub vol: Option<f32>,
    pub pan: Option<f32>,
    pub mute: Option<bool>,
    pub solo: Option<bool>,
}

/// Parse the `vol=<db> pan=<p> mute=0|1 solo=0|1` words of `MIXER set <track> ...`.
pub fn parse_set(words: &[&str]) -> Result<SetCmd, String> {
    let mut cmd = SetCmd::default();
    if words.is_empty() {
        return Err("nothing to set: vol=<db> pan=<p> mute=0|1 solo=0|1".into());
    }
    for w in words {
        let (k, v) = w.split_once('=').ok_or_else(|| format!("{w}: expected key=value"))?;
        let flag = |v: &str| match v {
            "0" => Ok(false),
            "1" => Ok(true),
            _ => Err(format!("{k}={v}: expected 0 or 1")),
        };
        let num = |v: &str| v.parse::<f32>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("{k}={v}: expected a number"));
        match k {
            "vol" => cmd.vol = Some(num(v)?),
            "pan" => cmd.pan = Some(num(v)?),
            "mute" => cmd.mute = Some(flag(v)?),
            "solo" => cmd.solo = Some(flag(v)?),
            _ => return Err(format!("unknown setting {k}")),
        }
    }
    Ok(cmd)
}

pub fn gain_to_db(g: f32) -> f32 {
    if g <= 1e-7 { -144.0 } else { 20.0 * g.log10() }
}

/// dB text for a fader or a meter: `-inf` at the floor.
pub fn db_text(db: f32) -> String {
    if db <= -143.0 { "-inf".to_string() } else { format!("{db:.1}") }
}

/// The audio tracks of `s` in strip order (the master is separate).
pub fn track_ids(s: &Session) -> Vec<TrackId> {
    s.tracks.iter().filter(|t| t.kind == TrackKind::Audio).map(|t| t.id).collect()
}

/// The session's master track, if it has one (a session made here always does).
pub fn master_id(s: &Session) -> Option<TrackId> {
    s.tracks.iter().find(|t| t.kind == TrackKind::Master).map(|t| t.id)
}

pub(super) fn any_solo(s: &Session) -> bool {
    s.tracks.iter().any(|t| t.mixer.solo && !t.inactive)
}

/// The mix engine's rule: silent when muted, or when another track is soloed (unless solo-safe).
pub fn audible(s: &Session, id: TrackId) -> bool {
    let Some(t) = s.track(id) else { return false };
    if t.kind == TrackKind::Master {
        return true;
    }
    !(t.mixer.mute || (any_solo(s) && !t.mixer.solo && !t.mixer.solo_safe))
}

/// Apply `cmd` to a strip of `s`; the model clamps what it is given (fader -144..+12 dB, pan -1..1).
pub fn set(s: &mut Session, id: TrackId, cmd: SetCmd) -> Result<(), String> {
    let t = s.track_mut(id).ok_or("no such track")?;
    if let Some(v) = cmd.vol {
        t.mixer.volume_db = v;
    }
    if let Some(p) = cmd.pan {
        // A mono strip has one pan; a stereo strip's pan is a balance both channels carry.
        let n = t.mixer.pan.len().max(1);
        t.mixer.pan = vec![p; n];
    }
    if let Some(m) = cmd.mute {
        t.mixer.mute = m;
    }
    if let Some(v) = cmd.solo {
        t.mixer.solo = v;
    }
    t.mixer.sanitize();
    Ok(())
}

/// Track by 1-based number, or `master`.
pub fn resolve(s: &Session, word: &str) -> Result<TrackId, String> {
    if word.eq_ignore_ascii_case("master") {
        return master_id(s).ok_or_else(|| "this session has no master".to_string());
    }
    let n: usize = word.parse().map_err(|_| format!("{word}: a track number from 1, or master"))?;
    n.checked_sub(1).and_then(|i| track_ids(s).get(i).copied()).ok_or_else(|| format!("no track {n}"))
}

/// Fader position (0..1, the model's taper) of a strip.
pub fn fader_pos(s: &Session, id: TrackId) -> f32 {
    s.track(id).map_or(0.0, |t| fader_db_to_pos(t.mixer.volume_db))
}

/// Move a fader by position through the model's taper.
pub fn set_fader_pos(s: &mut Session, id: TrackId, pos: f32) {
    let _ = set(s, id, SetCmd { vol: Some(fader_pos_to_db(pos)), ..SetCmd::default() });
}
