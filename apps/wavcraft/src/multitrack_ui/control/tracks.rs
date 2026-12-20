//! Track management control verbs (`TRACK`).

use wavcraft_core::multitrack::soundcraft_model::{ChannelFormat, TrackKind};
use wavcraft_core::multitrack::{MtError, parse_track_format};

use super::super::state::MtView;
use super::{no_session, usage, word};

impl MtView {
    pub(super) fn track_control(&mut self, w: &[String]) -> Result<String, MtError> {
        let mt = self.mt.as_mut().ok_or_else(no_session)?;
        let verb = word(w, 0);
        match verb {
            "add" if word(w, 1).eq_ignore_ascii_case("video") => {
                mt.add_video_track(Some(word(w, 2)).filter(|n| !n.is_empty()))?;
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
                let id = mt.find_track(word(w, 1))?;
                mt.set_track_format(id, parse_track_format(word(w, 2))?)?;
                Ok("OK".into())
            }
            "remove" if w.len() == 2 => {
                let id = mt.find_track(word(w, 1))?;
                mt.remove_track(id)?;
                Ok(format!("OK tracks={}", mt.track_count()))
            }
            "rename" if w.len() == 3 => {
                let id = mt.find_track(word(w, 1))?;
                mt.rename_track(id, word(w, 2))?;
                Ok("OK".into())
            }
            "mute" | "solo" if w.len() == 3 => {
                let id = mt.find_track(word(w, 1))?;
                let on = matches!(word(w, 2), "1" | "on");
                if verb == "mute" {
                    mt.set_mute(id, on)?
                } else {
                    mt.set_solo(id, on)?
                }
                Ok("OK".into())
            }
            "arm" if w.len() == 2 || w.len() == 3 => {
                let id = mt.find_track(word(w, 1))?;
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
                let id = mt.find_track(word(w, 1))?;
                mt.disarm_track(id)?;
                Ok("OK".into())
            }
            "volume" if w.len() == 3 => {
                let id = mt.find_track(word(w, 1))?;
                mt.set_volume_db(id, word(w, 2).parse().map_err(|_| MtError("volume is a number of dB".into()))?)?;
                Ok("OK".into())
            }
            _ => usage(
                "TRACK add [name] [fmt=mono|stereo|5.1] | format <track> mono|stereo|5.1 | remove <track> | rename <track> <new> | mute|solo <track> 0|1 | volume <track> <dB> | arm <track> [input=<ch>] | disarm <track>",
            ),
        }
    }
}
