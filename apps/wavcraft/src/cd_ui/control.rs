//! Control verb `CD` command handling for scripting the CD Layout view.

use std::path::Path;
use std::sync::Arc;

use wavcraft_core::DocState;
use wavcraft_core::cd::{CdError, DiscLimit, format_msf};

use crate::multitrack_ui::tokens;

use super::CdView;

impl CdView {
    /// One `CD …` control line; the answer starts `OK` or `ERR`.
    pub fn control(&mut self, rest: &str, current: Option<Arc<DocState>>, sessions: &Path) -> String {
        let words = match tokens(rest) {
            Ok(w) => w,
            Err(e) => return format!("ERR {e}"),
        };
        match self.control_inner(&words, current, sessions) {
            Ok(s) => s,
            Err(e) => format!("ERR {e}"),
        }
    }

    fn control_inner(&mut self, w: &[String], current: Option<Arc<DocState>>, sessions: &Path) -> Result<String, CdError> {
        let word = |i: usize| w.get(i).map(String::as_str).unwrap_or("");
        let usage = |u: &str| Err(CdError(format!("usage: {u}")));
        // Track numbers are 1-based, as in the list.
        let index = |s: &str| s.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).ok_or_else(|| CdError("<i> is a track number from 1".into()));
        match word(0) {
            "add" if w.len() == 2 => {
                self.add_file(Path::new(word(1)), sessions)?;
                Ok(format!("OK tracks={}", self.layout.tracks.len()))
            }
            "adddoc" => {
                let d = current.ok_or_else(|| CdError("no document is open".into()))?;
                self.layout.add(d, "document");
                Ok(format!("OK tracks={}", self.layout.tracks.len()))
            }
            "pause" if w.len() == 3 => {
                let secs: f64 = word(2).parse().map_err(|_| CdError("<s> is a number of seconds".into()))?;
                self.layout.set_pause(index(word(1))?, secs)?;
                Ok("OK".into())
            }
            "meta" if w.len() >= 3 => {
                let i = index(word(1))?;
                // A bad field puts the whole track back as it was.
                let mut pairs = Vec::new();
                for kv in &w[2..] {
                    pairs.push(kv.split_once('=').ok_or_else(|| CdError("fields are key=value (title, performer, isrc)".into()))?);
                }
                let backup = self.layout.tracks.get(i).cloned().ok_or_else(|| CdError(format!("no track {}", i + 1)))?;
                let result = pairs.iter().try_for_each(|(k, v)| self.layout.set_meta(i, k, v));
                if result.is_err() {
                    self.layout.tracks[i] = backup;
                }
                result?;
                Ok("OK".into())
            }
            "move" if w.len() == 3 => {
                self.layout.move_track(index(word(1))?, index(word(2))?)?;
                Ok("OK".into())
            }
            "remove" if w.len() == 2 => {
                self.layout.remove(index(word(1))?)?;
                Ok(format!("OK tracks={}", self.layout.tracks.len()))
            }
            "limit" if matches!(word(1), "74" | "80") => {
                self.layout.limit = if word(1) == "74" { DiscLimit::Min74 } else { DiscLimit::Min80 };
                Ok("OK".into())
            }
            "view" => {
                self.show = true;
                Ok("OK view=cd".into())
            }
            "state" => {
                let tracks: Vec<String> = self
                    .layout
                    .tracks
                    .iter()
                    .zip(self.layout.timeline())
                    .map(|(t, p)| {
                        format!(
                            "{{\"name\":{:?},\"title\":{:?},\"isrc\":{:?},\"pause\":{},\"index01\":\"{}\",\"frames\":{}}}",
                            t.name,
                            t.title,
                            t.isrc,
                            t.pause_secs,
                            format_msf(p.index01),
                            p.frames
                        )
                    })
                    .collect();
                Ok(format!(
                    "OK total={} frames={} limit={} over={} [{}]",
                    format_msf(self.layout.total_frames()),
                    self.layout.total_frames(),
                    self.layout.limit.minutes(),
                    self.layout.over_limit(),
                    tracks.join(",")
                ))
            }
            "export" if w.len() == 2 => self.export(Path::new(word(1))).map(|m| format!("OK {m}")),
            _ => usage(
                "CD add <path> | adddoc | pause <i> <s> | meta <i> title=.. performer=.. isrc=.. | move <i> <j> | remove <i> | limit 74|80 | view | state | export <dir>",
            ),
        }
    }
}
