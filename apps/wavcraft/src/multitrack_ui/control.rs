//! Multitrack text control verbs (`SESSION`, `TRACK`, `CLIP`, `CLIPPROP`, `AUTO`, `SMARKER`, `VIEW`, etc.)
//! and the control-line tokenizer (`tokens`).

use std::path::PathBuf;

use wavcraft_core::Document;
use wavcraft_core::multitrack::automation::parse_param;
use wavcraft_core::multitrack::soundcraft_model::{AutoParam, ChannelFormat, ClipId, TrackId, TrackKind};
use wavcraft_core::multitrack::{AudioType, ClipProps, MtError, Multitrack, VideoMeta, bit_depth_from_bits, parse_track_format};

use super::state::MtView;
use super::transport::{start_recording, stop_recording, stop_result};

const CLIPPROP_USAGE: &str = "CLIPPROP <track> <i> [tempo=<bpm>|none] [beats=<n>|none] [key=<text>] [name=<s>] [gain=<db>]";

fn toggle(v: &mut Vec<ClipId>, id: ClipId) {
    if let Some(i) = v.iter().position(|x| *x == id) {
        v.remove(i);
    } else {
        v.push(id);
    }
}

/// Split a control line into words; double quotes keep spaces inside one word.
pub fn tokens(line: &str) -> Result<Vec<String>, String> {
    let (mut out, mut cur, mut quoted, mut has) = (Vec::new(), String::new(), false, false);
    for ch in line.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                has = true;
            }
            c if c.is_whitespace() && !quoted => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            c => {
                cur.push(c);
                has = true;
            }
        }
    }
    if quoted {
        return Err("an opening \" has no closing one".into());
    }
    if has {
        out.push(cur);
    }
    Ok(out)
}

impl MtView {
    /// One control line for `AUTO`: add / move / delete / thin / show / state (f109).
    fn auto_control(&mut self, w: &[String]) -> Result<String, MtError> {
        let word = |i: usize| w.get(i).map(String::as_str).unwrap_or("");
        let usage = || {
            Err(MtError(
                "usage: AUTO add <track> <param> <t> <v> | move <track> <param> <i> <t> <v> | delete <track> <param> <i> | thin <track> <param> <tol> | show <track> <param>|off | state"
                    .into(),
            ))
        };
        let num = |i: usize, what: &str| word(i).parse::<f64>().map_err(|_| MtError(format!("{what} is a number")));
        let mt = self.mt.as_mut().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
        let verb = word(0);
        if verb == "state" && w.len() == 1 {
            let shown: Vec<(TrackId, AutoParam)> = self.lanes.iter().map(|(i, p)| (*i, p.clone())).collect();
            return Ok(format!("OK {}", mt.automation_state(&shown)));
        }
        if w.len() < 3 {
            return usage();
        }
        let id = mt.find_track(word(1))?;
        if verb == "show" && w.len() == 3 {
            if word(2) == "off" {
                self.lanes.remove(&id);
            } else {
                self.lanes.insert(id, parse_param(word(2))?);
            }
            self.show = true;
            return Ok("OK".into());
        }
        let param = parse_param(word(2))?;
        let index = |i: usize| word(i).parse::<usize>().map_err(|_| MtError("<i> is a point number from 0".into()));
        let count = |mt: &Multitrack| mt.lane(id, &param).map_or(0, |l| l.points.len());
        match (verb, w.len()) {
            ("add", 5) => {
                let i = mt.automation_add(id, &param, num(3, "<t>")?, num(4, "<v>")? as f32)?;
                Ok(format!("OK index={i} points={}", count(mt)))
            }
            ("move", 6) => {
                let i = mt.automation_move(id, &param, index(3)?, num(4, "<t>")?, num(5, "<v>")? as f32)?;
                Ok(format!("OK index={i} points={}", count(mt)))
            }
            ("delete", 4) => {
                mt.automation_delete(id, &param, index(3)?)?;
                Ok(format!("OK points={}", count(mt)))
            }
            ("thin", 4) => {
                let n = mt.automation_thin(id, &param, num(3, "<tol>")? as f32)?;
                Ok(format!("OK removed={n} points={}", count(mt)))
            }
            _ => usage(),
        }
    }

    /// One control line for `SESSION`, `TRACK`, `CLIP` or `VIEW`; the answer starts `OK` or `ERR`.
    pub fn control(&mut self, cmd: &str, rest: &str, doc: Option<&Document>) -> String {
        let words = match tokens(rest) {
            Ok(w) => w,
            Err(e) => return format!("ERR {e}"),
        };
        match self.control_inner(cmd, &words, doc) {
            Ok(s) => s,
            Err(e) => format!("ERR {e}"),
        }
    }

    /// `SMARKER add <t> [end]` | `rename <i> <name>` | `delete <i>` | `next` | `prev` | `playhead <t>`
    /// | `select <a> <b>` | `addhere` | `addsel` | `state` (session markers, f110; `<i>` counts from 1).
    fn smarker(&mut self, w: &[String]) -> Result<String, MtError> {
        let word = |i: usize| w.get(i).map(String::as_str).unwrap_or("");
        let usage = || {
            Err(MtError("usage: SMARKER add <t> [end] | rename <i> <name> | delete <i> | next | prev | playhead <t> | select <a> <b> | addhere | addsel | state".into()))
        };
        let mt = self.mt.as_mut().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
        let num = |i: usize| word(i).parse::<f64>().map_err(|_| MtError(format!("{:?} is not a number of seconds", word(i))));
        let pos = |i: usize| word(i).parse::<usize>().map_err(|_| MtError(format!("{:?} is not a marker number", word(i))));
        match (word(0), w.len()) {
            ("add", 2 | 3) => {
                let end = if w.len() == 3 { Some(num(2)?) } else { None };
                let i = mt.add_marker(None, num(1)?, end)?;
                Ok(format!("OK index={i} markers={}", mt.marker_count()))
            }
            ("addhere", 1) => Ok(format!("OK index={} markers={}", mt.add_marker_at_playhead()?, mt.marker_count())),
            ("addsel", 1) => Ok(format!("OK index={} markers={}", mt.add_marker_from_selection()?, mt.marker_count())),
            ("rename", 3) => mt.rename_marker(pos(1)?, word(2)).map(|()| "OK".into()),
            ("delete", 2) => mt.delete_marker(pos(1)?).map(|()| format!("OK markers={}", mt.marker_count())),
            ("next", 1) => Ok(format!("OK index={} playhead={}", mt.next_marker()?, mt.playhead_seconds())),
            ("prev", 1) => Ok(format!("OK index={} playhead={}", mt.prev_marker()?, mt.playhead_seconds())),
            ("playhead", 2) => mt.set_playhead(num(1)?).map(|()| "OK".into()),
            ("select", 3) => mt.set_selection(num(1)?, num(2)?).map(|()| "OK".into()),
            ("state", 1) => Ok(format!("OK {}", mt.markers_state_json())),
            _ => usage(),
        }
    }

    fn control_inner(&mut self, cmd: &str, w: &[String], doc: Option<&Document>) -> Result<String, MtError> {
        if cmd == "SMARKER" {
            return self.smarker(w);
        }
        let word = |i: usize| w.get(i).map(String::as_str).unwrap_or("");
        let usage = |u: &str| Err(MtError(format!("usage: {u}")));
        match (cmd, word(0)) {
            ("AUTO", _) => self.auto_control(w),
            ("VIEW", v @ ("waveform" | "multitrack")) => {
                self.show = v == "multitrack";
                Ok(format!("OK view={v}"))
            }
            ("VIEW", _) => usage("VIEW waveform|multitrack"),
            ("CLIPTYPE", _) => {
                let mt = self.mt.as_mut().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
                const U: &str = "CLIPTYPE <track> <i[,j...]|all> dialogue|music|sfx|ambience|none | CLIPTYPE filter dialogue|music|sfx|ambience|all";
                if word(0) == "filter" && w.len() == 2 {
                    mt.type_filter = if word(1).eq_ignore_ascii_case("all") { None } else { AudioType::parse(word(1))? };
                    return Ok(format!("OK filter={}", mt.type_filter.map_or("all", AudioType::key)));
                }
                if w.len() != 3 {
                    return usage(U);
                }
                let track = mt.find_track(word(0))?;
                let t = AudioType::parse(word(2))?;
                let n = mt.session.track(track).map_or(0, |tr| tr.clips().len());
                let positions: Vec<usize> = if word(1) == "all" {
                    (1..=n).collect()
                } else {
                    word(1)
                        .split(',')
                        .map(|x| x.parse().map_err(|_| MtError(format!("{x:?} is not a clip number (1-based)"))))
                        .collect::<Result<_, _>>()?
                };
                let ids = positions.iter().map(|p| mt.clip_at(track, *p)).collect::<Result<Vec<_>, _>>()?;
                mt.set_clip_type(&ids, t)?;
                Ok(format!("OK clips={}", ids.len()))
            }
            ("SESSION", "new") if w.len() >= 2 => {
                let (mut rate, mut bits, mut master) = (48_000_u32, 24_u32, ChannelFormat::Stereo);
                for kv in &w[2..] {
                    match kv.split_once('=') {
                        Some(("master", "stereo")) => master = ChannelFormat::Stereo,
                        Some(("master", "5.1")) => master = ChannelFormat::Surround51,
                        Some(("master", _)) => return usage("master=stereo|5.1"),
                        Some(("rate", v)) => rate = v.parse().map_err(|_| MtError("rate=<hz>".into()))?,
                        Some(("depth" | "bits", v)) => bits = v.parse().map_err(|_| MtError("depth=16|24|32".into()))?,
                        _ => return usage("SESSION new <name> [rate=48000] [depth=16|24|32] [master=stereo|5.1]"),
                    }
                }
                let depth = bit_depth_from_bits(bits).ok_or_else(|| MtError("depth must be 16, 24 or 32 (float)".into()))?;
                self.create_with_master(word(1), rate, depth, master)?;
                Ok("OK".into())
            }
            ("SESSION", "new") => usage("SESSION new <name> [rate=48000] [depth=16|24|32] [master=stereo|5.1]"),
            ("MASTER", _) => {
                let mt = self.mt.as_mut().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
                if w.is_empty() {
                    return usage("MASTER vol=<dB> mute=0|1");
                }
                for kv in w {
                    match kv.split_once('=') {
                        Some(("vol" | "volume", v)) => mt.set_master_volume_db(v.parse().map_err(|_| MtError("vol is a number of dB".into()))?)?,
                        Some(("mute", v)) => mt.set_master_mute(matches!(v, "1" | "on"))?,
                        _ => return usage("MASTER vol=<dB> mute=0|1"),
                    }
                }
                Ok("OK".into())
            }
            ("SPLAY", _) => {
                let mt = self.mt.as_ref().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
                let at: f64 = if w.is_empty() { 0.0 } else { word(0).parse().map_err(|_| MtError("usage: SPLAY [seconds]".into()))? };
                if !at.is_finite() || at < 0.0 {
                    return usage("SPLAY [seconds], 0 or more");
                }
                if mt.session.content_end() <= 0 {
                    return Err(MtError("the session has no clips to play".into()));
                }
                self.transport.play(mt, mt.session.sample_rate.samples(at));
                Ok("OK".into())
            }
            ("PUNCH", verb) => {
                let mt = self.mt.as_mut().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
                let rate = mt.session.sample_rate;
                let secs = |i: usize| -> Result<f64, MtError> {
                    let v: f64 = word(i).parse().map_err(|_| MtError("seconds must be numbers".into()))?;
                    if v.is_finite() && v >= 0.0 { Ok(v) } else { Err(MtError("seconds must be 0 or more".into())) }
                };
                match verb {
                    "set" if w.len() == 3 => mt.punch.set(rate.samples(secs(1)?), rate.samples(secs(2)?))?,
                    "preroll" if w.len() == 2 => mt.punch.preroll = rate.samples(secs(1)?),
                    "on" | "off" if w.len() == 1 => {
                        if verb == "on" && mt.punch.range.is_none() {
                            return Err(MtError("no punch range: PUNCH set <in_s> <out_s> first".into()));
                        }
                        mt.punch.on = verb == "on";
                    }
                    _ => return usage("PUNCH set <in_s> <out_s> | PUNCH preroll <s> | PUNCH on|off"),
                }
                Ok("OK".into())
            }
            ("SREC", "start") => {
                let mt = self.mt.as_mut().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
                let at: f64 = if w.len() >= 2 {
                    word(1).parse().map_err(|_| MtError("usage: SREC start [seconds]".into()))?
                } else {
                    mt.punch.record_start().map_or(0.0, |s| mt.session.sample_rate.seconds(s))
                };
                if !at.is_finite() || at < 0.0 {
                    return usage("SREC start [seconds], 0 or more");
                }
                start_recording(&mut self.recorder, mt, &mut self.transport, &self.take_dir, at)?;
                Ok("OK".into())
            }
            ("SREC", "stop") => {
                let mt = self.mt.as_mut().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
                let (n, f) = stop_recording(&mut self.recorder, mt, &mut self.transport)?;
                let n = stop_result(n, &f)?;
                Ok(format!("OK takes={n}"))
            }
            ("SREC", _) => usage("SREC start [seconds] | SREC stop"),
            ("SSTOP", _) => {
                self.transport.stop();
                Ok("OK".into())
            }
            ("SESSION", "state") => match &self.mt {
                Some(mt) => {
                    let mut v = mt.state_value();
                    v["playing"] = self.transport.is_playing().into();
                    v["position"] = (self.transport.position() as f64 / f64::from(mt.rate())).into();
                    v["underruns"] = self.transport.underruns().into();
                    v["recording"] = self.recorder.is_some().into();
                    Ok(format!("OK view={} {v}", if self.show { "multitrack" } else { "waveform" }))
                }
                None => Ok(format!("OK view={} none", if self.show { "multitrack" } else { "waveform" })),
            },
            ("SESSION", "save") if w.len() == 2 => {
                let mt = self.mt.as_mut().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
                let r = mt.save_to(&PathBuf::from(word(1)))?;
                self.message = None;
                Ok(format!("OK exported={} offline={} path={}", r.exported, r.offline, r.path.display()))
            }
            ("SESSION", "open") if w.len() == 2 => {
                let offline = self.open_session(&PathBuf::from(word(1)))?;
                Ok(format!("OK offline={offline}"))
            }
            ("SESSION", _) => usage("SESSION new <name> [rate=] [depth=] | SESSION state | SESSION save <path> | SESSION open <path>"),
            ("TRACK", verb) => {
                let mt = self.mt.as_mut().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
                match verb {
                    "add" if word(1).eq_ignore_ascii_case("video") => {
                        mt.add_video_track(Some(word(2)).filter(|n| !n.is_empty()))?;
                        Ok(format!("OK tracks={}", mt.session.tracks.iter().filter(|t| t.kind != TrackKind::Master).count()))
                    }
                    "add" => {
                        // `TRACK add [name] [mono|stereo|5.1]` or `TRACK add [name] fmt=mono|stereo|5.1`.
                        let mut format = ChannelFormat::Stereo;
                        let mut name: Option<&str> = None;
                        for (i, a) in w.iter().enumerate().skip(1) {
                            if let Some(f) = a.strip_prefix("fmt=") {
                                format = parse_track_format(f)?;
                            } else if i == 1 {
                                name = Some(a.as_str()).filter(|n| !n.is_empty());
                            } else if i == 2 {
                                format = parse_track_format(a)?;
                            } else {
                                return usage("TRACK add [name] [fmt=mono|stereo|5.1]");
                            }
                        }
                        mt.add_track_format(name, format)?;
                        Ok(format!("OK tracks={}", mt.track_count()))
                    }
                    "format" if w.len() == 3 => {
                        let id = mt.find_track(word(1))?;
                        mt.set_track_format(id, parse_track_format(word(2))?)?;
                        Ok("OK".into())
                    }
                    "remove" if w.len() == 2 => {
                        let id = mt.find_track(word(1))?;
                        mt.remove_track(id)?;
                        Ok(format!("OK tracks={}", mt.track_count()))
                    }
                    "rename" if w.len() == 3 => {
                        let id = mt.find_track(word(1))?;
                        mt.rename_track(id, word(2))?;
                        Ok("OK".into())
                    }
                    "mute" | "solo" if w.len() == 3 => {
                        let id = mt.find_track(word(1))?;
                        let on = matches!(word(2), "1" | "on");
                        if verb == "mute" {
                            mt.set_mute(id, on)?
                        } else {
                            mt.set_solo(id, on)?
                        }
                        Ok("OK".into())
                    }
                    "arm" if w.len() == 2 || w.len() == 3 => {
                        let id = mt.find_track(word(1))?;
                        let input = match w.get(2) {
                            None => None,
                            Some(kv) => Some(
                                kv.strip_prefix("input=")
                                    .and_then(|v| v.parse::<usize>().ok())
                                    .ok_or_else(|| MtError("usage: TRACK arm <track> [input=<channel>]".into()))?,
                            ),
                        };
                        mt.arm_track(id, input)?;
                        Ok("OK".into())
                    }
                    "disarm" if w.len() == 2 => {
                        let id = mt.find_track(word(1))?;
                        mt.disarm_track(id)?;
                        Ok("OK".into())
                    }
                    "volume" if w.len() == 3 => {
                        let id = mt.find_track(word(1))?;
                        mt.set_volume_db(id, word(2).parse().map_err(|_| MtError("volume is a number of dB".into()))?)?;
                        Ok("OK".into())
                    }
                    _ => usage(
                        "TRACK add [name] [fmt=mono|stereo|5.1] | format <track> mono|stereo|5.1 | remove <track> | rename <track> <new> | mute|solo <track> 0|1 | volume <track> <dB> | arm <track> [input=<ch>] | disarm <track>",
                    ),
                }
            }
            ("CLIP", "add") if w.len() == 4 => {
                let mt = self.mt.as_mut().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
                let id = mt.find_track(word(1))?;
                let at: f64 = word(3).parse().map_err(|_| MtError("<at_seconds> is a number".into()))?;
                if mt.session.track(id).is_some_and(|t| t.kind == TrackKind::Video) {
                    let path = PathBuf::from(word(2));
                    let i = crate::video::probe(&path).map_err(MtError)?;
                    let meta = VideoMeta { width: i.width, height: i.height, fps: i.fps, duration: i.duration, codec: i.codec };
                    mt.add_clip_video(id, &path.to_string_lossy(), &meta, at)?;
                } else {
                    mt.add_clip_file(id, &PathBuf::from(word(2)), at)?;
                }
                Ok(format!("OK clips={}", mt.clip_count()))
            }
            ("CLIP", "adddoc") if w.len() == 3 => {
                let mt = self.mt.as_mut().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
                let id = mt.find_track(word(1))?;
                let at: f64 = word(2).parse().map_err(|_| MtError("<at_seconds> is a number".into()))?;
                let d = doc.ok_or_else(|| MtError("no document is open".into()))?;
                mt.add_clip_document(id, d, at)?;
                Ok(format!("OK clips={}", mt.clip_count()))
            }
            ("CLIPPROP", _) if w.len() >= 2 => {
                let mt = self.mt.as_mut().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
                let t = mt.find_track(word(0))?;
                let i: usize = word(1).parse().map_err(|_| MtError("<i> is a 0-based clip number".into()))?;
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
            ("CLIP", "select") if w.len() == 2 && word(1) == "none" => {
                self.sel_clips.clear();
                Ok("OK selected=0".into())
            }
            ("CLIP", "select") if w.len() == 3 => {
                let mt = self.mt.as_ref().ok_or_else(|| MtError("no session: SESSION new <name> first".into()))?;
                let id = mt.find_track(word(1))?;
                let n: usize = word(2).parse().map_err(|_| MtError("<n> is the clip's 1-based position on the track".into()))?;
                let clip = mt
                    .session
                    .track(id)
                    .and_then(|t| t.clips().get(n.wrapping_sub(1)))
                    .map(|c| c.id)
                    .ok_or_else(|| MtError(format!("no clip {n} on that track")))?;
                toggle(&mut self.sel_clips, clip);
                Ok(format!("OK selected={}", self.sel_clips.len()))
            }
            _ => usage("CLIP add <track> <path> <at_seconds> | CLIP adddoc <track> <at_seconds> | CLIP select <track> <n> | CLIP select none"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavcraft_core::mtrecord::Recorder;

    #[test]
    fn quotes_keep_spaces_in_one_word() {
        assert_eq!(tokens(r#"add "Lead Vox" /tmp/a b.wav 1.5"#).unwrap(), ["add", "Lead Vox", "/tmp/a", "b.wav", "1.5"]);
        assert_eq!(tokens(r#"add "Lead Vox" "/tmp/a b.wav" 1.5"#).unwrap().len(), 4);
        assert!(tokens(r#"add "open"#).is_err());
        assert_eq!(tokens("").unwrap().len(), 0);
    }

    #[test]
    fn the_control_verbs_set_the_master() {
        let mut v = MtView::default();
        assert!(v.control("MASTER", "vol=-3", None).starts_with("ERR no session"));
        assert!(v.control("SESSION", "new X master=quad", None).starts_with("ERR"));
        assert_eq!(v.control("SESSION", "new X master=5.1", None), "OK");
        assert_eq!(v.control("TRACK", "add Surr 5.1", None), "OK tracks=1");
        assert_eq!(v.control("MASTER", "vol=-6 mute=1", None), "OK");
        let st = v.control("SESSION", "state", None);
        assert!(st.contains(r#""master":{"channels":6"#) && st.contains(r#""mute":true"#) && st.contains(r#""volume_db":-6.0"#), "{st}");
        assert!(v.control("MASTER", "vol=x", None).starts_with("ERR"));
        assert_eq!(v.control("SESSION", "new Y", None), "OK");
        assert_eq!(v.control("TRACK", "add Surr 5.1", None), "OK tracks=1", "a 5.1 track is allowed beside a stereo master too (#333)");
    }

    #[test]
    fn cliptype_assigns_one_or_many_and_sets_the_filter() {
        let mut v = MtView::default();
        assert!(v.control("CLIPTYPE", "1 1 music", None).starts_with("ERR no session"));
        v.control("SESSION", "new T", None);
        v.control("TRACK", "add A", None);
        assert!(v.control("CLIPTYPE", "A 1 music", None).starts_with("ERR no clip 1"));
        assert!(v.control("CLIPTYPE", "A all music", None).starts_with("ERR no clips"));
        assert!(v.control("CLIPTYPE", "A 1", None).starts_with("ERR usage"));
        assert!(v.control("CLIPTYPE", "filter foley", None).starts_with("ERR no audio type"));
        assert_eq!(v.control("CLIPTYPE", "filter sfx", None), "OK filter=sfx");
        assert!(v.control("SESSION", "state", None).contains(r#""filter":"sfx""#));
        assert_eq!(v.control("CLIPTYPE", "filter all", None), "OK filter=all");
    }

    #[test]
    fn the_control_verbs_make_a_session_with_tracks() {
        let mut v = MtView::default();
        assert!(v.control("TRACK", "add", None).starts_with("ERR no session"));
        assert_eq!(v.control("SESSION", "new Demo rate=44100 depth=16", None), "OK");
        assert!(v.show, "making a session shows it");
        assert_eq!(v.control("TRACK", "add Drums", None), "OK tracks=1");
        assert_eq!(v.control("TRACK", "add", None), "OK tracks=2");
        assert_eq!(v.control("TRACK", "add Sur fmt=5.1", None), "OK tracks=3");
        assert!(v.control("TRACK", "add Bad fmt=7.1", None).starts_with("ERR"));
        assert_eq!(v.control("TRACK", "format Sur mono", None), "OK");
        assert_eq!(v.control("TRACK", "remove Sur", None), "OK tracks=2");
        assert_eq!(v.control("TRACK", r#"rename 2 "Lead Vox""#, None), "OK");
        assert!(v.control("TRACK", "rename 2 drums", None).starts_with("ERR"));
        assert_eq!(v.control("TRACK", "remove drums", None), "OK tracks=1");
        assert!(v.control("SESSION", "state", None).contains(r#""name":"Lead Vox""#));
        assert!(v.control("SESSION", "new X rate=3", None).starts_with("ERR"));
        assert_eq!(v.control("VIEW", "waveform", None), "OK view=waveform");
        assert!(v.control("CLIP", "add 1 /nonexistent/x.wav 0", None).starts_with("ERR cannot read"));
    }

    #[test]
    fn smarker_verbs_add_rename_navigate_and_delete() {
        let mut v = MtView::default();
        assert!(v.control("SMARKER", "add 1", None).starts_with("ERR no session"));
        v.control("SESSION", "new Demo", None);
        assert_eq!(v.control("SMARKER", "add 4", None), "OK index=1 markers=1");
        assert_eq!(v.control("SMARKER", "add 1 2.5", None), "OK index=1 markers=2");
        assert_eq!(v.control("SMARKER", "rename 2 \"Last one\"", None), "OK");
        assert!(v.control("SMARKER", "state", None).contains(r#""name":"Last one""#));
        assert_eq!(v.control("SMARKER", "next", None), "OK index=1 playhead=1");
        assert_eq!(v.control("SMARKER", "next", None), "OK index=2 playhead=4");
        assert!(v.control("SMARKER", "next", None).starts_with("ERR"));
        assert_eq!(v.control("SMARKER", "prev", None), "OK index=1 playhead=1");
        assert_eq!(v.control("SMARKER", "delete 1", None), "OK markers=1");
        assert!(v.control("SMARKER", "delete 5", None).starts_with("ERR"));
        assert!(v.control("SMARKER", "add x", None).starts_with("ERR"));
        assert!(v.control("SMARKER", "bogus", None).starts_with("ERR usage"));
    }

    #[test]
    fn save_and_open_by_control_keep_the_state() {
        let dir = std::env::temp_dir().join(format!("wavcraft-ui-sf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("s.wcsession");
        let mut v = MtView::default();
        assert!(v.control("SESSION", &format!("save {}", file.display()), None).starts_with("ERR no session"));
        v.control("SESSION", "new Demo", None);
        v.control("TRACK", "add Drums", None);
        let before = v.control("SESSION", "state", None);
        assert!(v.control("SESSION", &format!("save {}", file.display()), None).starts_with("OK exported=0"));
        let mut w = MtView::default();
        assert_eq!(w.control("SESSION", &format!("open {}", file.display()), None), "OK offline=0");
        assert_eq!(w.control("SESSION", "state", None), before);
        assert!(w.control("SESSION", &format!("open {}", dir.join("nope").display()), None).starts_with("ERR"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_session_is_refused_while_recording() {
        let tmp = std::env::temp_dir().join(format!("wavcraft-mtui-{}", std::process::id()));
        let mut v = MtView::default();
        assert_eq!(v.control("SESSION", "new A", None), "OK");
        assert_eq!(v.control("TRACK", "add Vox", None), "OK tracks=1");
        let plans = {
            let mt = v.mt.as_mut().unwrap();
            let id = mt.session.tracks[0].id;
            mt.arm_track(id, Some(1)).unwrap();
            mt.plan_takes(&tmp, 8)
        };
        v.recorder = Some(Recorder::start_fake(plans, 48_000, 0).unwrap());
        let answer = v.control("SESSION", "new B", None);
        assert!(answer.starts_with("ERR") && answer.contains("stop it first"), "{answer}");
        assert!(v.control("SESSION", "state", None).contains(r#""name":"A""#), "the session is still the first one");
        assert!(v.recorder.is_some(), "and the recording goes on");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn clipprop_needs_a_session_and_a_clip_and_checks_its_values() {
        let mut v = MtView::default();
        assert!(v.control("CLIPPROP", "1 0 tempo=90", None).starts_with("ERR no session"));
        v.control("SESSION", "new Demo", None);
        v.control("TRACK", "add Drums", None);
        assert!(v.control("CLIPPROP", "1 0 tempo=90", None).starts_with("ERR the track has 0 clip"));
        assert!(v.control("CLIPPROP", "1", None).starts_with("ERR usage"));
        assert!(v.control("CLIPPROP", "1 x", None).starts_with("ERR <i>"));
        assert!(v.control("CLIPPROP", "nope 0", None).starts_with("ERR no track"));
    }

    #[test]
    fn the_auto_verbs_add_move_delete_and_thin_points() {
        let mut v = MtView::default();
        assert!(v.control("AUTO", "state", None).starts_with("ERR no session"));
        v.control("SESSION", "new Demo", None);
        v.control("TRACK", "add Drums", None);
        assert_eq!(v.control("AUTO", "add Drums volume 1 0", None), "OK index=0 points=1");
        assert_eq!(v.control("AUTO", "add 1 vol 2 -3", None), "OK index=1 points=2");
        assert_eq!(v.control("AUTO", "add 1 volume 3 -6", None), "OK index=2 points=3");
        assert_eq!(v.control("AUTO", "move Drums volume 0 4 -9", None), "OK index=2 points=3");
        assert_eq!(v.control("AUTO", "thin Drums volume 0.5", None), "OK removed=1 points=2");
        assert_eq!(v.control("AUTO", "delete Drums volume 0", None), "OK points=1");
        assert!(v.control("AUTO", "delete Drums volume 5", None).starts_with("ERR no point 5"));
        assert!(v.control("AUTO", "add Drums mute 1 1", None).starts_with("ERR automation lanes here"));
        assert!(v.control("AUTO", "add Drums pan x 1", None).starts_with("ERR"));
        assert_eq!(v.control("AUTO", "show Drums pan", None), "OK");
        let st = v.control("AUTO", "state", None);
        assert!(st.contains(r#""shown":{"Drums":"pan"}"#) && st.contains(r#""volume":[[4.0,-9.0]]"#), "{st}");
    }
}
