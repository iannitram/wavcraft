//! Clip placement, property, type, and selection control verbs (`CLIP`, `CLIPPROP`, `CLIPTYPE`).

use std::path::PathBuf;

use wavcraft_core::Document;
use wavcraft_core::multitrack::soundcraft_model::{ClipId, TrackKind};
use wavcraft_core::multitrack::{AudioType, ClipProps, MtError, VideoMeta};

use super::super::state::MtView;
use super::{CLIP_USAGE, no_session, usage, word};

const CLIPPROP_USAGE: &str = "CLIPPROP <track> <i> [tempo=<bpm>|none] [beats=<n>|none] [key=<text>] [name=<s>] [gain=<db>]";

fn toggle(v: &mut Vec<ClipId>, id: ClipId) {
    if let Some(i) = v.iter().position(|x| *x == id) {
        v.remove(i);
    } else {
        v.push(id);
    }
}

impl MtView {
    pub(super) fn clip_control(&mut self, cmd: &str, w: &[String], doc: Option<&Document>) -> Result<String, MtError> {
        match (cmd, word(w, 0)) {
            ("CLIPTYPE", _) => {
                let mt = self.mt.as_mut().ok_or_else(no_session)?;
                const U: &str = "CLIPTYPE <track> <i[,j...]|all> dialogue|music|sfx|ambience|none | CLIPTYPE filter dialogue|music|sfx|ambience|all";
                if word(w, 0) == "filter" && w.len() == 2 {
                    mt.type_filter = if word(w, 1).eq_ignore_ascii_case("all") { None } else { AudioType::parse(word(w, 1))? };
                    return Ok(format!("OK filter={}", mt.type_filter.map_or("all", AudioType::key)));
                }
                if w.len() != 3 {
                    return usage(U);
                }
                let track = mt.find_track(word(w, 0))?;
                let t = AudioType::parse(word(w, 2))?;
                let n = mt.session.track(track).map_or(0, |tr| tr.clips().len());
                let positions: Vec<usize> = if word(w, 1) == "all" {
                    (1..=n).collect()
                } else {
                    word(w, 1)
                        .split(',')
                        .map(|x| x.parse().map_err(|_| MtError(format!("{x:?} is not a clip number (1-based)"))))
                        .collect::<Result<_, _>>()?
                };
                let ids = positions.iter().map(|p| mt.clip_at(track, *p)).collect::<Result<Vec<_>, _>>()?;
                mt.set_clip_type(&ids, t)?;
                Ok(format!("OK clips={}", ids.len()))
            }
            ("CLIP", "add") if w.len() == 4 => {
                let mt = self.mt.as_mut().ok_or_else(no_session)?;
                let id = mt.find_track(word(w, 1))?;
                let at: f64 = word(w, 3).parse().map_err(|_| MtError("<at_seconds> is a number".into()))?;
                if mt.session.track(id).is_some_and(|t| t.kind == TrackKind::Video) {
                    let path = PathBuf::from(word(w, 2));
                    let i = crate::video::probe(&path).map_err(MtError)?;
                    let meta = VideoMeta { width: i.width, height: i.height, fps: i.fps, duration: i.duration, codec: i.codec };
                    mt.add_clip_video(id, &path.to_string_lossy(), &meta, at)?;
                } else {
                    mt.add_clip_file(id, &PathBuf::from(word(w, 2)), at)?;
                }
                Ok(format!("OK clips={}", mt.clip_count()))
            }
            ("CLIP", "adddoc") if w.len() == 3 => {
                let mt = self.mt.as_mut().ok_or_else(no_session)?;
                let id = mt.find_track(word(w, 1))?;
                let at: f64 = word(w, 2).parse().map_err(|_| MtError("<at_seconds> is a number".into()))?;
                let d = doc.ok_or_else(|| MtError("no document is open".into()))?;
                mt.add_clip_document(id, d, at)?;
                Ok(format!("OK clips={}", mt.clip_count()))
            }
            ("CLIPPROP", _) if w.len() >= 2 => {
                let mt = self.mt.as_mut().ok_or_else(no_session)?;
                let t = mt.find_track(word(w, 0))?;
                let i: usize = word(w, 1).parse().map_err(|_| MtError("<i> is a 0-based clip number".into()))?;
                let clip = mt.clip_at_index(t, i)?;
                let mut p = ClipProps::default();
                let opt = |v: &str, what: &str| -> Result<Option<f64>, MtError> {
                    if v.is_empty() || v == "none" { Ok(None) } else { v.parse().map(Some).map_err(|_| MtError(format!("{what} is a number"))) }
                };
                for kv in &w[2..] {
                    match kv.split_once('=') {
                        Some(("name", v)) => p.name = Some(v.into()),
                        Some(("gain", v)) => p.gain_db = Some(v.parse().map_err(|_| MtError("gain is a number of dB".into()))?),
                        Some(("tempo" | "bpm", v)) => p.bpm = Some(opt(v, "tempo")?),
                        Some(("beats", v)) => p.beats = Some(opt(v, "beats")?),
                        Some(("key", v)) => p.key = Some((!v.is_empty() && v != "none").then(|| v.to_string())),
                        _ => return usage(CLIPPROP_USAGE),
                    }
                }
                mt.set_clip_props(t, clip, &p)?;
                Ok("OK".into())
            }
            ("CLIPPROP", _) => usage(CLIPPROP_USAGE),
            ("CLIP", "select") if w.len() == 2 && word(w, 1) == "none" => {
                self.sel_clips.clear();
                Ok("OK selected=0".into())
            }
            ("CLIP", "select") if w.len() == 3 => {
                let mt = self.mt.as_ref().ok_or_else(no_session)?;
                let id = mt.find_track(word(w, 1))?;
                let n: usize = word(w, 2).parse().map_err(|_| MtError("<n> is the clip's 1-based position on the track".into()))?;
                let clip = mt
                    .session
                    .track(id)
                    .and_then(|t| t.clips().get(n.wrapping_sub(1)))
                    .map(|c| c.id)
                    .ok_or_else(|| MtError(format!("no clip {n} on that track")))?;
                toggle(&mut self.sel_clips, clip);
                Ok(format!("OK selected={}", self.sel_clips.len()))
            }
            _ => usage(CLIP_USAGE),
        }
    }
}
