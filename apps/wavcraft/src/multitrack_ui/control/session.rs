//! Session lifecycle, master bus, transport, punch, and recording control verbs
//! (`SESSION`, `MASTER`, `SPLAY`, `SSTOP`, `PUNCH`, `SREC`).

use std::path::PathBuf;

use wavcraft_core::multitrack::soundcraft_model::ChannelFormat;
use wavcraft_core::multitrack::{MtError, bit_depth_from_bits};

use super::super::state::MtView;
use super::super::transport::{start_recording, stop_recording, stop_result};
use super::{no_session, usage, word};

impl MtView {
    pub(super) fn session_control(&mut self, cmd: &str, w: &[String]) -> Result<String, MtError> {
        match (cmd, word(w, 0)) {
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
                self.create_with_master(word(w, 1), rate, depth, master)?;
                Ok("OK".into())
            }
            ("SESSION", "new") => usage("SESSION new <name> [rate=48000] [depth=16|24|32] [master=stereo|5.1]"),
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
                let mt = self.mt.as_mut().ok_or_else(no_session)?;
                let r = mt.save_to(&PathBuf::from(word(w, 1)))?;
                self.message = None;
                let answer = format!("OK exported={} offline={} path={}", r.exported, r.offline, r.path.display());
                self.mark_saved();
                Ok(answer)
            }
            ("SESSION", "open") if w.len() == 2 => {
                let offline = self.open_session(&PathBuf::from(word(w, 1)))?;
                Ok(format!("OK offline={offline}"))
            }
            ("SESSION", _) => usage("SESSION new <name> [rate=] [depth=] | SESSION state | SESSION save <path> | SESSION open <path>"),
            ("MASTER", _) => {
                let mt = self.mt.as_mut().ok_or_else(no_session)?;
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
                let mt = self.mt.as_ref().ok_or_else(no_session)?;
                let at: f64 = if w.is_empty() { 0.0 } else { word(w, 0).parse().map_err(|_| MtError("usage: SPLAY [seconds]".into()))? };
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
                let mt = self.mt.as_mut().ok_or_else(no_session)?;
                let rate = mt.session.sample_rate;
                let secs = |i: usize| -> Result<f64, MtError> {
                    let v: f64 = word(w, i).parse().map_err(|_| MtError("seconds must be numbers".into()))?;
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
                let mt = self.mt.as_mut().ok_or_else(no_session)?;
                let at: f64 = if w.len() >= 2 {
                    word(w, 1).parse().map_err(|_| MtError("usage: SREC start [seconds]".into()))?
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
                let mt = self.mt.as_mut().ok_or_else(no_session)?;
                let (n, f) = stop_recording(&mut self.recorder, mt, &mut self.transport)?;
                let n = stop_result(n, &f)?;
                Ok(format!("OK takes={n}"))
            }
            ("SREC", _) => usage("SREC start [seconds] | SREC stop"),
            ("SSTOP", _) => {
                self.transport.stop();
                Ok("OK".into())
            }
            _ => usage("SESSION new <name> [rate=] [depth=] | SESSION state | SESSION save <path> | SESSION open <path>"),
        }
    }
}
