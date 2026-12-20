//! `BATCH …` control verb handling and status line formatting.

use std::path::{Path, PathBuf};

use wavcraft_core::batch::{self, Op, Outcome};

use super::state::BatchPanel;

impl BatchPanel {
    /// The answer to `BATCH status`.
    pub fn status_line(&self) -> String {
        let (ok, failed, cancelled) = self.counts();
        let done = self.results.iter().flatten().count();
        let results: Vec<String> = self
            .job
            .inputs
            .iter()
            .zip(&self.results)
            .map(|(i, r)| {
                let name = i.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                match r {
                    Some(Outcome::Ok { output }) => format!("{name}:ok:{}", output.display()),
                    Some(Outcome::Failed { reason }) => format!("{name}:failed:{}", reason.replace('|', "/")),
                    Some(Outcome::Cancelled) => format!("{name}:cancelled"),
                    None => format!("{name}:pending"),
                }
            })
            .collect();
        format!(
            "running={} files={} done={done} ok={ok} failed={failed} cancelled={cancelled} overall={:.2} steps={} overwrite={} results={}",
            u8::from(self.running()),
            self.job.inputs.len(),
            self.overall,
            self.job.ops.iter().map(|o| o.describe().replace(' ', "_")).collect::<Vec<_>>().join(";"),
            u8::from(self.job.overwrite),
            results.join(" | ")
        )
    }

    /// `BATCH <rest>`: add, op, out, overwrite, clear, run, cancel, status.
    pub fn control(&mut self, rest: &str, sessions_root: &Path, ctx: &egui::Context) -> String {
        let (verb, arg) = rest.trim().split_once(' ').map_or((rest.trim(), ""), |(v, a)| (v, a.trim()));
        let reply = |r: Result<String, String>| r.map_or_else(|e| format!("ERR {e}"), |s| format!("OK{}{s}", if s.is_empty() { "" } else { " " }));
        match verb {
            "add" if !arg.is_empty() => reply(self.add_path(Path::new(arg)).map(|n| format!("added={n} files={}", self.job.inputs.len()))),
            "op" if arg == "clear" => {
                self.job.ops.clear();
                "OK".to_string()
            }
            "op" => reply(Op::parse(arg).map(|op| {
                self.job.ops.push(op);
                format!("steps={}", self.job.ops.len())
            })),
            "out" if !arg.is_empty() => {
                let (folder, pattern) = match arg.rsplit_once(" pattern=") {
                    Some((f, p)) => (f.trim(), Some(p.trim())),
                    None => (arg, None),
                };
                if let Some(p) = pattern {
                    if let Err(e) = batch::output_name(p, Path::new("x.wav"), 0) {
                        return format!("ERR {e}");
                    }
                    self.job.pattern = p.to_string();
                }
                self.job.out_dir = PathBuf::from(folder);
                "OK".to_string()
            }
            "overwrite" => match arg {
                "on" | "off" => {
                    self.job.overwrite = arg == "on";
                    "OK".to_string()
                }
                _ => "ERR BATCH overwrite on|off".to_string(),
            },
            "clear" if !self.running() => {
                self.job.inputs.clear();
                self.results.clear();
                "OK".to_string()
            }
            "run" => reply(self.start(sessions_root, ctx).map(|()| String::new())),
            "cancel" => {
                self.cancel();
                "OK".to_string()
            }
            "status" => format!("OK {}", self.status_line()),
            _ => "ERR BATCH add <path> | op <normalize peak=-1|gain db=3|mono|clear> | out <folder> [pattern=<p>] | overwrite on|off | clear | run | cancel | status".to_string(),
        }
    }
}
