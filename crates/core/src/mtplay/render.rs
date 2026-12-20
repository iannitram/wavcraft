//! Offline multitrack rendering and render-snapshot master mute helper.

use soundcraft_model::time::{Range, Samples};
use soundcraft_model::{AutomationMode, Session, TrackKind};

use crate::multitrack::Multitrack;
use crate::multitrack::clip_ops::{needs_render_prep, prepare_render_session};

/// The main mix of `frames` frames starting at `start` (in session frames), planar. Offline, on
/// the calling thread: sources are read directly, not through read-ahead.
pub fn render(mt: &Multitrack, start: Samples, frames: usize) -> Vec<Vec<f32>> {
    let range = Range::new(start, start + frames as i64);
    let master_muted = mt.session.tracks.iter().any(|t| t.kind == TrackKind::Master && t.mixer.mute);
    let prep = needs_render_prep(&mt.session);
    if master_muted || prep {
        let mut session = mt.session.clone();
        if prep {
            prepare_render_session(&mut session);
        }
        if master_muted {
            apply_master_mute(&mut session);
        }
        soundcraft_mix::render_range(&session, range, 1024)
    } else {
        soundcraft_mix::render_range(&mt.session, range, 1024)
    }
}

/// Silence a muted master track in the render/playback snapshot by setting `-144 dB` and disabling automation.
///
/// The engine's master block reads only `volume_db_at`; disabling automation prevents it from
/// overriding exact-zero gain while leaving the user's live session untouched.
pub(super) fn apply_master_mute(session: &mut Session) {
    for track in &mut session.tracks {
        if track.kind == TrackKind::Master && track.mixer.mute {
            track.mixer.volume_db = -144.0;
            track.mixer.automation_mode = AutomationMode::Off;
        }
    }
}
