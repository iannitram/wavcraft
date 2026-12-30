//! Control-channel dispatch handlers for `OSCLIP`, `MARKERS`, `MARKER`, `PLAYLIST`, `FRAMETIMES` ....

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `OSCLIP`, `MARKERS`, `MARKER`, `PLAYLIST`, `FRAMETIMES` ....
    pub(in crate::app) fn control_dispatch_group_05_osclip(&mut self, cmd: &str, rest: &str) -> String {
        match cmd {
            // Scripted checks of the system clipboard: what is on it, or put a file there as if
            // another program had.
            "OSCLIP" => match rest.split_once(' ') {
                Some(("set", path)) => match self.os_clipboard.put_foreign(Path::new(path)) {
                    Ok(()) => "OK".to_string(),
                    Err(e) => format!("ERR {e}"),
                },
                _ => {
                    let (first, ours) = self.os_clipboard.peek();
                    format!("OK ours={} path={}", u8::from(ours), first.map_or("-".to_string(), |p| p.display().to_string()))
                }
            },
            // The markers of the current state, in order: `OK count=<n> <id>,<start>,<end>,<name>;…`.
            "MARKERS" => {
                let list: Vec<String> = self.editor.as_ref().map_or_else(Vec::new, |e| {
                    e.history.current().markers().iter().map(|m| format!("{},{},{},{}", m.id, m.start, m.end, m.name)).collect()
                });
                format!("OK count={} {}", list.len(), list.join(";"))
            }
            // `MARKER rename <i> <name>`, `MARKER move <i> <frame>`, `MARKER select <i> [add]`: <i> is the
            // position in the MARKERS list (from 0).
            "MARKER" => self.control_marker(rest),
            // `PLAYLIST add <marker> [loops=<n>] | move <i> <j> | remove <i> | loops <i> <n> | play | stop | clear | state | sequence`.
            "PLAYLIST" => self.control_playlist(rest),
            // `FRAMETIMES` → `OK n=<n> median_ms=<x> p95_ms=<x> worst_ms=<x> over=<n>` (B1.3); `FRAMETIMES reset` → `OK n=0`.
            "FRAMETIMES" => match rest.trim() {
                "reset" => {
                    self.frame_times.clear();
                    "OK n=0".to_string()
                }
                "" => {
                    let times: Vec<f64> = self.frame_times.iter().copied().collect();
                    let s = wavcraft_core::frame_stats::summarize_frames(&times);
                    format!("OK n={} median_ms={:.2} p95_ms={:.2} worst_ms={:.2} over={}", s.count, s.median_ms, s.p95_ms, s.worst_ms, s.over_budget)
                }
                _ => "ERR FRAMETIMES [reset]".to_string(),
            },
            "PEAKCACHE" => match rest.trim() {
                "info" => {
                    let (files, bytes) = wavcraft_core::peakcache::info(&self.peak_dir);
                    let last = self
                        .peak_report
                        .as_ref()
                        .map_or_else(|| "last=none last_ms=0".to_string(), |r| format!("last={} last_ms={:.1}", r.result, r.ms));
                    format!("OK files={files} bytes={bytes} cap={} {last}", wavcraft_core::peakcache::DEFAULT_CAP_BYTES)
                }
                "clear" => format!("OK removed={}", wavcraft_core::peakcache::clear(&self.peak_dir)),
                _ => "ERR PEAKCACHE info|clear".to_string(),
            },
            "PROPERTIES" => match &self.doc {
                Some(d) => {
                    let parts: Vec<String> =
                        d.properties().into_iter().map(|(k, v)| format!("{}={}", k.to_lowercase().replace(' ', "_"), v)).collect();
                    format!("OK {}", parts.join(" | "))
                }
                None => "ERR PROPERTIES needs a file open".to_string(),
            },
            // Play frames <from> <to> (scripted checks of playback from the store). With no
            // numbers, play from the selection (to its end, or the file's end for a cursor), as Space does.
            "PLAY" => {
                self.ab_leave_before_for_new_play();
                let mut it = rest.split_whitespace().map(str::parse::<usize>);
                match (it.next(), it.next(), &self.doc) {
                    _ if rest.trim().is_empty() => match &self.doc {
                        Some(doc) => {
                            let frames = doc.frames();
                            let to = if self.selection.is_empty() { frames } else { self.selection.end() };
                            self.player.play(self.selection.start().min(frames), to.min(frames));
                            format!("OK playing={}", u8::from(self.player.is_playing()))
                        }
                        None => "ERR PLAY needs a file open".to_string(),
                    },
                    (Some(Ok(a)), Some(Ok(b)), Some(doc)) => {
                        self.player.play(a.min(doc.frames()), b.min(doc.frames()));
                        "OK".to_string()
                    }
                    _ => "ERR PLAY <from> <to>, in frames, with a file open".to_string(),
                }
            }
            // Simulate the system's default output device changing (the next frame reopens it, at
            // the same place: f48).
            "DEVICE_CHANGED" => {
                self.player.simulate_device_change();
                "OK".to_string()
            }
            // METRONOME on|off | countin <bars> | volume <0..1> | clicks <start_s> <end_s> | render <start_s> <end_s>
            "METRONOME" => self.control_metronome(rest),
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
