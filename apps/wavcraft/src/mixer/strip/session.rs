//! Session strip queries, audibility rules, mutations, and fader taper helpers.

use soundcraft_model::{Session, TrackId, TrackKind, fader_db_to_pos, fader_pos_to_db};

use super::command::SetCmd;

/// The audio tracks of `s` in strip order (the master is separate).
pub fn track_ids(s: &Session) -> Vec<TrackId> {
    s.tracks.iter().filter(|t| t.kind == TrackKind::Audio).map(|t| t.id).collect()
}

/// The session's master track, if it has one (a session made here always does).
pub fn master_id(s: &Session) -> Option<TrackId> {
    s.tracks.iter().find(|t| t.kind == TrackKind::Master).map(|t| t.id)
}

/// Whether any active track in `s` is currently soloed.
pub fn any_solo(s: &Session) -> bool {
    s.tracks.iter().any(|t| t.mixer.solo && !t.inactive)
}

/// The mix engine's rule: silent when muted, or when another track is soloed (unless solo-safe).
pub fn audible(s: &Session, id: TrackId) -> bool {
    let Some(t) = s.track(id) else { return false };
    if t.kind == TrackKind::Master {
        return true;
    }
    !t.mixer.mute && (t.mixer.solo || t.mixer.solo_safe || !any_solo(s))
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
