//! Control-channel playback and metronome handlers.

use crate::app::*;

impl WaveApp {
    /// `PLAYBACK [PLAY|STOP|QUALITY fast|high]`: act, then report the playback state (f05) and the device and conversion (f74).
    pub(in crate::app) fn playback_request(&mut self, rest: &str) -> String {
        let mut words = rest.split_whitespace();
        match (words.next().map(str::to_ascii_uppercase).as_deref(), words.next()) {
            (None, _) => {}
            (Some("PLAY"), _) => {
                if self.doc.is_none() {
                    return "ERR no file is open".to_string();
                }
                if !self.player.is_playing() {
                    self.toggle_play();
                }
            }
            (Some("STOP"), _) => self.player.stop(),
            (Some("QUALITY"), Some(word)) => match Quality::parse(word) {
                Some(q) => {
                    // With no settings folder the quality still applies (until WavCraft closes).
                    if let Err(e) = self.pref_set("playback_quality", q.as_str())
                        && self.settings_path.is_some()
                    {
                        return format!("ERR {e}");
                    }
                }
                None => return "ERR PLAYBACK QUALITY fast|high".to_string(),
            },
            _ => return "ERR PLAYBACK [PLAY|STOP|QUALITY fast|high]".to_string(),
        }
        let i = self.player.info();
        // The f05 fields first (`pos` is `position`, kept under both names), then f74's.
        format!(
            "OK playing={} pos={} underruns={} output={} device_rate={} doc_rate={} resampling={} quality={} position={} sink={}",
            u8::from(i.playing),
            i.position,
            i.underruns,
            if self.player.error.is_some() { "none" } else { "ok" },
            i.device_rate,
            i.doc_rate,
            u8::from(i.resampling),
            i.quality.as_str(),
            i.position,
            u8::from(i.test_sink)
        )
    }

    /// Set the metronome (View toolbar and the control channel).
    pub(in crate::app) fn set_metronome(&mut self, m: Metronome) {
        self.player.set_metronome(m, self.tempo);
    }

    /// `METRONOME ...` on the control channel (roadmap C201).
    pub(in crate::app) fn control_metronome(&mut self, rest: &str) -> String {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let mut m = self.player.metronome();
        let rate = self.editor.as_ref().map_or(0, |e| e.history.current().sample_rate());
        let status = |m: &Metronome| format!("OK metronome={} countin={} volume={}", u8::from(m.on), m.count_in_bars, m.volume);
        match words.as_slice() {
            [] => status(&m),
            ["on"] | ["off"] => {
                m.on = words[0] == "on";
                self.set_metronome(m);
                status(&m)
            }
            ["countin", bars] => match bars.parse::<u32>() {
                Ok(b) if b <= 16 => {
                    m.count_in_bars = b;
                    self.set_metronome(m);
                    status(&m)
                }
                _ => "ERR METRONOME countin <bars>, 0 to 16".to_string(),
            },
            ["volume", v] => match v.parse::<f32>() {
                Ok(v) if (0.0..=1.0).contains(&v) => {
                    m.volume = v;
                    self.set_metronome(m);
                    status(&m)
                }
                _ => "ERR METRONOME volume <0 to 1>".to_string(),
            },
            [verb @ ("clicks" | "render"), a, b] => {
                let (Ok(a), Ok(b)) = (a.parse::<f64>(), b.parse::<f64>()) else {
                    return format!("ERR METRONOME {verb} <start_s> <end_s>, in seconds");
                };
                if rate == 0 || !a.is_finite() || !b.is_finite() || b < a {
                    return format!("ERR METRONOME {verb} <start_s> <end_s>: needs an open file and start <= end");
                }
                let track = wavcraft_core::metronome::ClickTrack::new(self.tempo, rate);
                let join = |v: Vec<u64>| v.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
                if *verb == "clicks" {
                    let clicks = track.clicks_between(a, b);
                    let accents: Vec<String> = clicks.iter().map(|c| u8::from(c.accent).to_string()).collect();
                    format!("OK n={} frames={} accents={}", clicks.len(), join(clicks.iter().map(|c| c.frame).collect()), accents.join(","))
                } else {
                    // The frames where the player's own mixer puts a click, over silence (no sound device needed).
                    let to_frame = |s: f64| (s.max(0.0) * f64::from(rate)).round() as usize;
                    let onsets = self.player.render_clicks(to_frame(a), to_frame(b));
                    format!("OK n={} frames={}", onsets.len(), join(onsets.into_iter().map(|f| f as u64).collect()))
                }
            }
            _ => "ERR METRONOME on|off | countin <bars> | volume <0 to 1> | clicks <start_s> <end_s> | render <start_s> <end_s>".to_string(),
        }
    }
}
