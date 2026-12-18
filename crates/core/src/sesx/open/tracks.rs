//! Track registration, clip construction, and track parameter/automation population for `.sesx`.

use std::collections::HashMap;

use soundcraft_model::{AutoParam, BusId, Clip, Route, Session, SourceId, TrackHeight, TrackId, TrackKind};

use crate::sesx::SesxPassthrough;
use crate::sesx::convert::{hue_to_rgb, pan_sesx_to_model, sesx_env_norm_to_db};
use crate::sesx::xml_read::{RawClip, RawTrack, RawTrackKind};

pub(super) fn register_tracks<'a>(
    session: &mut Session,
    master_id: TrackId,
    tracks: &'a [RawTrack],
) -> (HashMap<String, BusId>, Vec<(TrackId, &'a RawTrack)>) {
    let mut bus_xml_to_id: HashMap<String, BusId> = HashMap::new();
    let mut created_tracks: Vec<(TrackId, &'a RawTrack)> = Vec::new();

    for tr in tracks {
        match tr.kind {
            RawTrackKind::Audio => {
                let name = if tr.name.is_empty() { None } else { Some(tr.name.as_str()) };
                let tid = session.add_track(TrackKind::Audio, tr.format, name);
                created_tracks.push((tid, tr));
            }
            RawTrackKind::Bus => {
                let bname = if tr.name.is_empty() { format!("Bus {}", bus_xml_to_id.len() + 1) } else { tr.name.clone() };
                let bus_id = session.add_bus(&bname, tr.format);
                let tid = session.add_track(TrackKind::Aux, tr.format, Some(&bname));
                if let Some(t) = session.track_mut(tid) {
                    t.mixer.input = Route::Bus(bus_id);
                }
                if !tr.xml_id.is_empty() {
                    bus_xml_to_id.insert(tr.xml_id.clone(), bus_id);
                }
                created_tracks.push((tid, tr));
            }
            RawTrackKind::Master => {
                created_tracks.push((master_id, tr));
            }
        }
    }
    (bus_xml_to_id, created_tracks)
}

pub(super) fn build_audio_clip(session: &mut Session, cl: &RawClip, src_id: SourceId) -> (Clip, Option<String>) {
    let cid = session.new_clip_id();
    let start = cl.start_point.max(0);
    let length = cl.end_point.saturating_sub(cl.start_point).max(1);
    let offset = cl.source_in_point.max(0);
    let clip_name = if cl.name.is_empty() { format!("Clip {}", cid.0) } else { cl.name.clone() };
    let mut clip = Clip::audio(cid, clip_name, src_id, offset, start, length);
    let src_span = cl.source_out_point.saturating_sub(cl.source_in_point);
    if src_span > 0 && (src_span - length).abs() > 2 {
        let ratio = length as f64 / src_span as f64;
        if ratio.is_finite() && (0.05..=20.0).contains(&ratio) {
            clip.stretch = ratio;
        }
    }
    clip.gain_db = cl.gain_db;
    clip.gain_env = cl.gain_env.clone();
    clip.muted = cl.muted;
    clip.time_locked = cl.locked_in_time;
    clip.fade_in = cl.fade_in;
    clip.fade_out = cl.fade_out;
    if cl.hue >= 0.0 {
        clip.color = Some(hue_to_rgb(cl.hue));
    }
    clip.sanitize();
    (clip, cl.rack_xml.clone())
}

pub(super) fn populate_track(
    session: &mut Session,
    tid: TrackId,
    tr: &RawTrack,
    output_route: Route,
    built_clips: Vec<(Clip, Option<String>)>,
    passthrough: &mut SesxPassthrough,
) {
    let Some(t) = session.track_mut(tid) else {
        return;
    };
    if !tr.name.is_empty() && tr.kind == RawTrackKind::Master {
        t.name = tr.name.clone();
    }
    if tr.hue >= 0.0 {
        t.color = hue_to_rgb(tr.hue);
    }
    if tr.height_px >= 16.0 {
        t.height = TrackHeight::from_points(tr.height_px);
    }
    t.hidden = tr.hidden;
    t.mixer.volume_db = tr.volume_db.clamp(-144.0, 12.0);
    t.mixer.mute = tr.mute;
    t.mixer.solo = tr.solo;
    t.mixer.solo_safe = tr.solo_safe;
    t.mixer.record_arm = tr.record_arm;
    t.mixer.input_monitor = tr.input_monitor;
    t.mixer.automation_mode = tr.auto_mode;
    t.mixer.pan = pan_sesx_to_model(tr.pan_pct, t.format);
    t.mixer.output = output_route;

    if tr.vol_kfs.len() >= 2 {
        let lane = t.lane_mut(&AutoParam::Volume);
        for k in &tr.vol_kfs {
            lane.set_point(k.offset.max(0), sesx_env_norm_to_db(k.value));
        }
    }
    if tr.pan_kfs.len() >= 2 {
        let lane = t.lane_mut(&AutoParam::Pan(0));
        for k in &tr.pan_kfs {
            lane.set_point(k.offset.max(0), (k.value.clamp(0.0, 1.0) * 2.0 - 1.0).clamp(-1.0, 1.0));
        }
    }
    if tr.mute_kfs.len() >= 2 {
        let lane = t.lane_mut(&AutoParam::Mute);
        for k in &tr.mute_kfs {
            lane.set_point(k.offset.max(0), if k.value >= 0.5 { 1.0 } else { 0.0 });
        }
    }
    if let Some(pl) = t.playlist_mut() {
        for (clip, rack) in built_clips {
            if let Some(r) = rack {
                passthrough.clip_racks.insert(clip.id, r);
            }
            pl.clips.push(clip);
        }
        pl.sort();
    }
}
