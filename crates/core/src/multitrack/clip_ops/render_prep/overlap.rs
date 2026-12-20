//! Non-destructive "top clip wins" overlap resolution for audio tracks.

use soundcraft_model::{Clip, ClipContent, ClipId, Fade, Session, TrackKind};

use super::clip_z_in;

/// Non-destructive "top clip wins": higher-z non-muted audio clips on the same track occlude
/// lower-z clips wherever they overlap in time.
pub(super) fn resolve_track_overlaps(session: &mut Session) {
    let mut next_id = session.all_clips().map(|c| c.id.0).max().unwrap_or(0).saturating_add(1);
    let z_map: Vec<(ClipId, i64)> = session.all_clips().map(|c| (c.id, clip_z_in(session, c.id))).collect();
    let z_of = |id: ClipId| z_map.iter().find(|(k, _)| *k == id).map_or(id.0 as i64, |(_, z)| *z);

    for track in &mut session.tracks {
        if track.kind != TrackKind::Audio {
            continue;
        }
        let Some(pl) = track.playlist_mut() else { continue };
        if pl.clips.len() < 2 {
            continue;
        }
        let mut active: Vec<Clip> = Vec::new();
        let mut passthrough: Vec<Clip> = Vec::new();
        for c in pl.clips.drain(..) {
            if c.muted || !c.is_audio() {
                passthrough.push(c);
            } else {
                active.push(c);
            }
        }
        // Frontmost clip first (highest z, then later start, then higher id).
        active.sort_by_key(|a| std::cmp::Reverse((z_of(a.id), a.start, a.id.0)));
        let mut covered: Vec<(i64, i64)> = Vec::new();
        let mut out: Vec<Clip> = Vec::with_capacity(active.len() + passthrough.len());
        for clip in active {
            let mut spans = vec![(clip.start, clip.end())];
            for &(c0, c1) in &covered {
                let mut next_spans = Vec::with_capacity(spans.len());
                for (s0, s1) in spans {
                    if c1 <= s0 || c0 >= s1 {
                        next_spans.push((s0, s1));
                    } else {
                        if s0 < c0 {
                            next_spans.push((s0, c0));
                        }
                        if c1 < s1 {
                            next_spans.push((c1, s1));
                        }
                    }
                }
                spans = next_spans;
                if spans.is_empty() {
                    break;
                }
            }
            covered.push((clip.start, clip.end()));
            let stretch = if clip.stretch.is_finite() && clip.stretch > 0.0 { clip.stretch } else { 1.0 };
            for (idx, (s0, s1)) in spans.into_iter().enumerate() {
                let len = s1 - s0;
                if len <= 0 {
                    continue;
                }
                let mut piece = clip.clone();
                if idx > 0 {
                    piece.id = ClipId(next_id);
                    next_id = next_id.saturating_add(1);
                }
                let delta_start = s0 - clip.start;
                if delta_start > 0 {
                    if let ClipContent::Audio { offset, .. } = &mut piece.content {
                        *offset = offset.saturating_add((delta_start as f64 / stretch).round() as i64);
                    }
                    piece.fade_in = Fade::default();
                }
                if s1 < clip.end() {
                    piece.fade_out = Fade::default();
                }
                piece.start = s0;
                piece.length = len;
                out.push(piece);
            }
        }
        out.extend(passthrough);
        pl.clips = out;
        pl.sort();
    }
}
