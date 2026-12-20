//! Render-session preparation: loop expansion and non-destructive "top clip wins" overlap
//! resolution for audio tracks.

use soundcraft_model::{Clip, ClipContent, ClipId, Fade, Session, TrackKind};

pub(super) fn z_key(id: ClipId) -> String {
    format!("clip_z.{}", id.0)
}

pub(super) fn loop_len_key(id: ClipId) -> String {
    format!("clip_loop_len.{}", id.0)
}

/// Z-order of `clip` within its track (higher renders and plays in front).
pub fn clip_z_in(session: &Session, clip: ClipId) -> i64 {
    session.edit.values.get(&z_key(clip)).copied().map_or(clip.0 as i64, |v| v.round() as i64)
}

/// Loop cycle length in samples for a looped clip (`None` when the clip is not looped).
pub fn clip_loop_len_in(session: &Session, clip: &Clip) -> Option<i64> {
    clip.loop_id?;
    let v = session.edit.values.get(&loop_len_key(clip.id)).copied().map(|x| x.round() as i64).unwrap_or(clip.length);
    (v > 0).then_some(v)
}

/// Returns `true` when [`prepare_render_session`] needs to rewrite any clip in `session`
/// (an unmuted audio clip needs loop expansion or two unmuted audio clips overlap on a track).
/// Callers such as [`crate::mtplay::render`] can borrow the session directly when this is `false`.
pub fn needs_render_prep(session: &Session) -> bool {
    for track in &session.tracks {
        if track.kind != TrackKind::Audio {
            continue;
        }
        let Some(pl) = track.playlist() else { continue };
        let mut prev_start = i64::MIN;
        let mut max_end = i64::MIN;
        let mut seen = false;
        for clip in &pl.clips {
            if clip.muted || !clip.is_audio() {
                continue;
            }
            if clip.loop_id.is_some() {
                let cycle = session.edit.values.get(&loop_len_key(clip.id)).copied().map(|x| x.round() as i64).unwrap_or(clip.length);
                if cycle > 0 && clip.length > cycle {
                    return true;
                }
            }
            let start = clip.start;
            let end = clip.end();
            if seen && (start < prev_start || start < max_end) {
                return true;
            }
            prev_start = start;
            max_end = max_end.max(end);
            seen = true;
        }
    }
    false
}

/// Expand looped audio clips whose length exceeds their loop cycle into contiguous cycle clips,
/// and apply Audition's "top clip wins" overlap rule on every audio track so only the frontmost
/// clip plays in any overlapped span. Runs on cloned render/playback snapshots only, leaving the
/// user's non-destructive session clips intact.
pub fn prepare_render_session(session: &mut Session) {
    expand_looped_clips(session);
    resolve_track_overlaps(session);
}

fn expand_looped_clips(session: &mut Session) {
    let mut next_id = session.all_clips().map(|c| c.id.0).max().unwrap_or(0).saturating_add(1);
    let values = session.edit.values.clone();
    let mut new_z: Vec<(ClipId, f64)> = Vec::new();
    for track in &mut session.tracks {
        if track.kind != TrackKind::Audio {
            continue;
        }
        let Some(pl) = track.playlist_mut() else { continue };
        let mut expanded = Vec::with_capacity(pl.clips.len());
        for clip in pl.clips.drain(..) {
            if clip.muted || !clip.is_audio() || clip.loop_id.is_none() {
                expanded.push(clip);
                continue;
            }
            let cycle = values.get(&loop_len_key(clip.id)).copied().map(|x| x.round() as i64).unwrap_or(clip.length);
            if cycle <= 0 || clip.length <= cycle {
                expanded.push(clip);
                continue;
            }
            let base_z = values.get(&z_key(clip.id)).copied().unwrap_or(clip.id.0 as f64);
            let total_end = clip.end();
            let mut pos = clip.start;
            let mut first = true;
            while pos < total_end {
                let seg_len = (total_end - pos).min(cycle);
                let mut seg = clip.clone();
                if !first {
                    seg.id = ClipId(next_id);
                    next_id = next_id.saturating_add(1);
                    new_z.push((seg.id, base_z));
                }
                seg.start = pos;
                seg.length = seg_len;
                seg.loop_id = None;
                if !first {
                    seg.fade_in = Fade::default();
                }
                if pos + seg_len < total_end {
                    seg.fade_out = Fade::default();
                }
                expanded.push(seg);
                pos = pos.saturating_add(seg_len);
                first = false;
            }
        }
        pl.clips = expanded;
        pl.sort();
    }
    for (id, z) in new_z {
        session.edit.values.insert(z_key(id), z);
    }
}

/// Non-destructive "top clip wins": higher-z non-muted audio clips on the same track occlude
/// lower-z clips wherever they overlap in time.
fn resolve_track_overlaps(session: &mut Session) {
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
