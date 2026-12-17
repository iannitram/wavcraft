//! Open an XML `.sesx` 1.9 session file into a live [`Multitrack`] session.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use soundcraft_audio_io::AudioBuffer;
use soundcraft_model::time::{Range, SampleRate, TempoMap};
use soundcraft_model::{
    AutoParam, BusId, ChannelFormat, Clip, MarkerKind, Route, Session, Source, SourceAudio, SourceId, TrackHeight, TrackId, TrackKind,
};

use super::convert::{file_format_for_path, hue_to_rgb, pan_sesx_to_model, sesx_env_norm_to_db};
use super::xml_read::{RawClip, RawFile, RawSesx, RawTrack, RawTrackKind, parse_sesx_xml, parse_xmp_markers};
use super::{SesxPassthrough, err};
use crate::multitrack::{MtError, Multitrack, fit_channels, read_audio_file, resample_model_buffer};
use crate::session_file::{MAX_SESSION_FILE_BYTES, resolve_path};

/// Resolve a `.sesx` `<file>` entry on disk using relative path, absolute path, and session subfolders.
fn locate_sesx_media(sesx_dir: &Path, file: &RawFile) -> PathBuf {
    let mut candidates = Vec::new();
    if !file.relative_path.is_empty() {
        candidates.push(resolve_path(sesx_dir, &file.relative_path));
    }
    if !file.absolute_path.is_empty() {
        candidates.push(PathBuf::from(&file.absolute_path));
    }
    let fname = Path::new(&file.relative_path)
        .file_name()
        .or_else(|| Path::new(&file.absolute_path).file_name())
        .and_then(|n| n.to_str())
        .map(str::to_string)
        .or_else(|| {
            file.relative_path
                .rsplit(['/', '\\'])
                .next()
                .filter(|s| !s.is_empty())
                .or_else(|| file.absolute_path.rsplit(['/', '\\']).next().filter(|s| !s.is_empty()))
                .map(str::to_string)
        });
    if let Some(name) = fname {
        candidates.push(sesx_dir.join(&name));
        candidates.push(sesx_dir.join("Imported Files").join(&name));
        candidates.push(sesx_dir.join("Recorded").join(&name));
    }
    for c in &candidates {
        if c.is_file() {
            return c.canonicalize().unwrap_or_else(|_| c.clone());
        }
    }
    candidates.into_iter().next().unwrap_or_else(|| sesx_dir.join(format!("file_{}.wav", file.id)))
}

fn build_base_session(session_name: String, raw: &RawSesx) -> (Session, TrackId, SampleRate) {
    let rate = SampleRate::new(raw.sample_rate).unwrap_or(SampleRate::HZ_48000);
    let master_fmt = match raw.master_format {
        ChannelFormat::Surround51 => ChannelFormat::Surround51,
        _ => ChannelFormat::Stereo,
    };

    let mut session = Session::new(session_name, rate);
    session.bit_depth = raw.bit_depth;
    session.timecode_start = raw.smpte_start;
    session.edit.playhead = raw.playhead;
    if raw.sel_dur > 0 {
        session.edit.selection = Range::new(raw.sel_start, raw.sel_start.saturating_add(raw.sel_dur));
    }
    if raw.bpm.is_finite()
        && (10.0..=1000.0).contains(&raw.bpm)
        && let Ok(tm) = TempoMap::new(raw.bpm, u32::from(raw.beats_per_bar), u32::from(raw.note_length))
    {
        session.tempo = tm;
    }
    if let Some(o) = session.outputs.first_mut() {
        o.format = master_fmt;
    }
    let master_id = session.add_track(TrackKind::Master, master_fmt, Some("Mix"));
    (session, master_id, rate)
}

fn compute_max_clip_src_ends(tracks: &[RawTrack]) -> HashMap<&str, u64> {
    let mut max_clip_src_end: HashMap<&str, u64> = HashMap::new();
    for tr in tracks {
        for cl in &tr.clips {
            let need = cl.source_out_point.max(cl.end_point.saturating_sub(cl.start_point)).max(1) as u64;
            let entry = max_clip_src_end.entry(cl.file_id.as_str()).or_insert(0);
            *entry = (*entry).max(need);
        }
    }
    max_clip_src_end
}

fn register_tracks<'a>(session: &mut Session, master_id: TrackId, tracks: &'a [RawTrack]) -> (HashMap<String, BusId>, Vec<(TrackId, &'a RawTrack)>) {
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

/// Decodes and caches each unique audio file once, resampled to the session sample rate.
struct MediaLoader<'a> {
    sesx_dir: &'a Path,
    rate: SampleRate,
    file_map: HashMap<&'a str, &'a RawFile>,
    max_clip_src_end: HashMap<&'a str, u64>,
    decoded_files: HashMap<String, (PathBuf, Result<AudioBuffer, String>)>,
    source_cache: HashMap<(String, ChannelFormat), SourceId>,
    reported_offline: HashSet<String>,
    messages: Vec<String>,
}

impl<'a> MediaLoader<'a> {
    fn new(sesx_dir: &'a Path, rate: SampleRate, files: &'a [RawFile], tracks: &'a [RawTrack]) -> Self {
        let file_map = files.iter().map(|f| (f.id.as_str(), f)).collect();
        let max_clip_src_end = compute_max_clip_src_ends(tracks);
        Self {
            sesx_dir,
            rate,
            file_map,
            max_clip_src_end,
            decoded_files: HashMap::new(),
            source_cache: HashMap::new(),
            reported_offline: HashSet::new(),
            messages: Vec::new(),
        }
    }

    fn resolve_source(&mut self, session: &mut Session, cl: &RawClip, format: ChannelFormat) -> Option<SourceId> {
        let key = (cl.file_id.clone(), format);
        if let Some(&existing) = self.source_cache.get(&key) {
            return Some(existing);
        }

        if !self.decoded_files.contains_key(&cl.file_id) {
            let raw_file = self.file_map.get(cl.file_id.as_str()).copied();
            let resolved_path = match raw_file {
                Some(rf) => locate_sesx_media(self.sesx_dir, rf),
                None => self.sesx_dir.join(format!("missing_{}.wav", cl.file_id)),
            };
            let loaded = if resolved_path.is_file() {
                read_audio_file(&resolved_path)
                    .and_then(|a| if a.sample_rate != self.rate.hz() { resample_model_buffer(a, self.rate.hz()) } else { Ok(a) })
                    .map_err(|e| e.0)
            } else {
                Err("file not found".to_string())
            };
            self.decoded_files.insert(cl.file_id.clone(), (resolved_path, loaded));
        }

        let (resolved, decoded) = self.decoded_files.get(&cl.file_id)?;
        let resolved_buf = resolved.clone();
        let src_name = resolved_buf
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(if cl.name.is_empty() { "clip" } else { cl.name.as_str() })
            .to_string();
        let sid = SourceId(session.alloc());

        let offline_reason = match decoded {
            Ok(buf) => match fit_channels(buf.clone(), format) {
                Ok(fitted) => {
                    let frames = fitted.frames() as u64;
                    let channels = u16::try_from(fitted.num_channels()).unwrap_or(2);
                    session.sources.push(Source {
                        id: sid,
                        name: src_name.clone(),
                        path: resolved_buf.to_string_lossy().into_owned(),
                        channels,
                        frames,
                        sample_rate: self.rate.hz(),
                        format: file_format_for_path(&resolved_buf),
                        time_reference: 0,
                        unsaved: false,
                    });
                    session.pool.insert(sid, Arc::new(SourceAudio::new(fitted)));
                    None
                }
                Err(e) => Some(e.0),
            },
            Err(reason) => Some(reason.clone()),
        };

        if let Some(reason) = offline_reason {
            let est = self.max_clip_src_end.get(cl.file_id.as_str()).copied().unwrap_or(self.rate.hz() as u64);
            session.sources.push(Source {
                id: sid,
                name: src_name.clone(),
                path: resolved_buf.to_string_lossy().into_owned(),
                channels: format.channels() as u16,
                frames: est,
                sample_rate: self.rate.hz(),
                format: file_format_for_path(&resolved_buf),
                time_reference: 0,
                unsaved: false,
            });
            if self.reported_offline.insert(cl.file_id.clone()) {
                self.messages.push(format!("\"{src_name}\" is offline: {} ({reason})", resolved_buf.display()));
            }
        }
        self.source_cache.insert(key, sid);
        Some(sid)
    }
}

fn build_audio_clip(session: &mut Session, cl: &RawClip, src_id: SourceId) -> (Clip, Option<String>) {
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

fn populate_track(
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

fn import_xmp_markers(session: &mut Session, xmp_xml: Option<&str>, rate_hz: u32) {
    let Some(xmp) = xmp_xml else {
        return;
    };
    for (name, start, end, comment) in parse_xmp_markers(xmp, rate_hz) {
        let kind = if end > start { MarkerKind::Selection } else { MarkerKind::Marker };
        let mid = session.add_marker(&name, kind, start, end);
        if !comment.is_empty()
            && let Some(m) = session.markers.iter_mut().find(|m| m.id == mid)
        {
            m.comments = comment;
        }
    }
}

/// Open an XML `.sesx` session file into a live [`Multitrack`] session.
///
/// Missing or unreadable media files are left offline and reported in the returned message list
/// rather than failing the open.
pub fn open_sesx(path: &Path) -> Result<(Multitrack, Vec<String>), MtError> {
    let path = std::path::absolute(path).map_err(|e| MtError(format!("bad path {}: {e}", path.display())))?;
    let meta = std::fs::metadata(&path).map_err(|e| MtError(format!("cannot read {}: {e}", path.display())))?;
    if meta.len() > MAX_SESSION_FILE_BYTES {
        return err(format!("{} is too big to be a session file", path.display()));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| MtError(format!("cannot read {}: {e}", path.display())))?;
    let raw = parse_sesx_xml(&text)?;

    let sesx_dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let sesx_dir = sesx_dir.canonicalize().unwrap_or(sesx_dir);
    let session_name = path.file_stem().and_then(|s| s.to_str()).filter(|s| !s.is_empty()).unwrap_or("Session").to_string();

    let (mut session, master_id, rate) = build_base_session(session_name, &raw);

    let mut passthrough = SesxPassthrough {
        app_version: raw.app_version,
        app_build: raw.app_build,
        audio_device_xml: raw.audio_device_xml,
        metronome_xml: raw.metronome_xml,
        properties_xml: raw.properties_xml,
        xmp_xml: raw.xmp_xml.clone(),
        clip_groups_xml: raw.clip_groups_xml,
        ..SesxPassthrough::default()
    };

    let mut loader = MediaLoader::new(&sesx_dir, rate, &raw.files, &raw.tracks);

    // First pass: register all bus tracks so audio tracks can resolve their `trackOutput` bus routes.
    let (bus_xml_to_id, created_tracks) = register_tracks(&mut session, master_id, &raw.tracks);

    // Second pass: populate track parameters, routing, automation, and clips.
    for (tid, tr) in created_tracks {
        if !tr.xml_id.is_empty() {
            passthrough.track_xml_ids.insert(tid, tr.xml_id.clone());
        }
        if let Some(ref rack) = tr.rack_xml {
            passthrough.track_racks.insert(tid, rack.clone());
        }
        if let Some(ref eq) = tr.eq_xml {
            passthrough.track_eqs.insert(tid, eq.clone());
        }

        // Prepare clip sources before mutably borrowing the track.
        let mut built_clips: Vec<(Clip, Option<String>)> = Vec::with_capacity(tr.clips.len());
        if tr.kind == RawTrackKind::Audio {
            for cl in &tr.clips {
                let Some(src_id) = loader.resolve_source(&mut session, cl, tr.format) else {
                    continue;
                };
                built_clips.push(build_audio_clip(&mut session, cl, src_id));
            }
        }

        let output_route = if tr.kind == RawTrackKind::Master {
            Route::Main
        } else if tr.output_type == "trackID" {
            bus_xml_to_id.get(&tr.output_id).copied().map_or(Route::Main, Route::Bus)
        } else {
            Route::Main
        };

        populate_track(&mut session, tid, tr, output_route, built_clips, &mut passthrough);
    }

    import_xmp_markers(&mut session, passthrough.xmp_xml.as_deref(), rate.hz());

    let messages = loader.messages;
    session.sanitize();
    log::info!(
        target: "wavcraft_core::sesx",
        "opened .sesx {:?}: {} track(s), {} source(s), {} offline",
        session.name,
        session.tracks.len(),
        session.sources.len(),
        messages.len()
    );
    let punch = crate::mtrecord::Punch::new(session.sample_rate.samples(crate::mtrecord::DEFAULT_PREROLL_S));
    let mt = Multitrack {
        session,
        takes: Vec::new(),
        punch,
        tempo_meta: BTreeMap::new(),
        file: Some(path),
        clip_types: HashMap::new(),
        type_filter: None,
        sesx_meta: Some(passthrough),
    };
    Ok((mt, messages))
}
