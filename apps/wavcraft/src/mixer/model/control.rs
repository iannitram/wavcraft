//! Control-channel `MIXER` verbs and state-line formatting for `MixerModel`.

use soundcraft_model::Session;

use super::super::strip::{StripState, any_solo, master_id, parse_set, resolve, set, track_ids};
use super::MixerModel;

impl MixerModel {
    /// `MIXER state`, one line: `OK tracks=<n> any_solo=<0|1> | master ... | t1 ... | t2 ...`.
    pub fn state_line(&mut self, s: &Session) -> String {
        self.measure(s);
        let one = |label: &str, st: &StripState| {
            format!(
                "{label} vol={:.2} pan={:.2} mute={} solo={} audible={} peak={:.1}",
                st.volume_db,
                st.pan,
                u8::from(st.mute),
                u8::from(st.solo),
                u8::from(st.audible),
                st.peak_db
            )
        };
        let ids = track_ids(s);
        let mut line = format!("OK tracks={} any_solo={}", ids.len(), u8::from(any_solo(s)));
        if let Some(st) = master_id(s).and_then(|m| self.strip(s, m)) {
            line.push_str(&format!(" | {}", one("master", &st)));
        }
        for (i, id) in ids.iter().enumerate() {
            if let Some(st) = self.strip(s, *id) {
                line.push_str(&format!(" | {}", one(&format!("t{}", i + 1), &st)));
            }
        }
        line
    }

    /// The control channel's `MIXER <state | set ...>` (what follows the verb); `None` is no session.
    pub fn control(&mut self, rest: &str, session: Option<&mut Session>) -> String {
        let Some(s) = session else { return "ERR MIXER: no multitrack session (SESSION new <name> first)".to_string() };
        let words: Vec<&str> = rest.split_whitespace().collect();
        match words.as_slice() {
            ["state"] => self.state_line(s),
            ["set", track, settings @ ..] => {
                let done = resolve(s, track).and_then(|id| parse_set(settings).and_then(|c| set(s, id, c)));
                match done {
                    Ok(()) => self.state_line(s),
                    Err(e) => format!("ERR MIXER set: {e}"),
                }
            }
            _ => "ERR MIXER state | MIXER set <track|master> vol=<db> pan=<p> mute=0|1 solo=0|1".to_string(),
        }
    }
}
