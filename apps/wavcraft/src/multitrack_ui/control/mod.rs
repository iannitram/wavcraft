//! Multitrack text control verbs (`SESSION`, `TRACK`, `CLIP`, `CLIPPROP`, `AUTO`, `SMARKER`, `VIEW`, etc.)
//! and the control-line tokenizer (`tokens`).

mod auto;
mod clips;
mod markers;
mod session;
mod tracks;

#[cfg(test)]
mod tests;

use wavcraft_core::Document;
use wavcraft_core::multitrack::MtError;

use super::state::MtView;

const CLIP_USAGE: &str = "CLIP add <track> <path> <at_seconds> | CLIP adddoc <track> <at_seconds> | CLIP select <track> <n> | CLIP select none";

fn word(w: &[String], i: usize) -> &str {
    w.get(i).map(String::as_str).unwrap_or("")
}

fn usage(u: &str) -> Result<String, MtError> {
    Err(MtError(format!("usage: {u}")))
}

fn no_session() -> MtError {
    MtError("no session: SESSION new <name> first".into())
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

    fn control_inner(&mut self, cmd: &str, w: &[String], doc: Option<&Document>) -> Result<String, MtError> {
        match cmd {
            "SMARKER" => self.smarker_control(w),
            "AUTO" => self.auto_control(w),
            "VIEW" => match word(w, 0) {
                v @ ("waveform" | "multitrack") => {
                    self.show = v == "multitrack";
                    Ok(format!("OK view={v}"))
                }
                _ => usage("VIEW waveform|multitrack"),
            },
            "SESSION" | "MASTER" | "SPLAY" | "PUNCH" | "SREC" | "SSTOP" => self.session_control(cmd, w),
            "TRACK" => self.track_control(w),
            "CLIP" | "CLIPPROP" | "CLIPTYPE" => self.clip_control(cmd, w, doc),
            _ => usage(CLIP_USAGE),
        }
    }
}
