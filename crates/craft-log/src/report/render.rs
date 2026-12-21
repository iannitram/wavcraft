//! Diagnostic report trailing sections (`switches`, `helpers`, `logs`) and text, JSON, and log
//! renderers for [`Report`].

use std::fmt::Write as _;
use std::path::Path;

use super::{Report, UNKNOWN, ffmpeg_helper, find_on_path, mask_home, switches};
use crate::line::escape;

impl Report {
    /// The switches in force: every environment variable starting with `CRAFT_`, `RUST_LOG`, and
    /// those starting with one of the app's `prefixes` (`FILMCRAFT_`, `WGPU_`), the home folder
    /// masked. A switch named in `secret` (`PHOTOCRAFT_CONTROL_TOKEN`), or whose name says it holds
    /// a secret ([`super::is_secret_name`]), shows only "set (***)".
    pub fn add_switches(&mut self, prefixes: &[&str], secret: &[&str]) {
        let vars: Vec<(String, String)> = std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.to_string_lossy().into_owned()))).collect();
        let found = switches(&vars, prefixes, secret);
        if found.is_empty() {
            self.add("switches", "environment", "none");
        }
        for (k, v) in found {
            self.add("switches", &k, mask_home(&v));
        }
    }

    /// Helper programs: ffmpeg (where it is on `PATH`, and its first version line). Waits for
    /// `ffmpeg -version` (up to 3 s): for `<app>-cli diagnostics`. A window app uses
    /// [`Report::add_helpers_later`] and [`super::log_helpers_in_background`] so its window never
    /// waits.
    pub fn add_helpers(&mut self) {
        self.add("helpers", "ffmpeg", ffmpeg_helper(find_on_path("ffmpeg")));
    }

    /// The helpers' field for a report logged before they are probed: it points at the line
    /// [`super::log_helpers_in_background`] writes when the answer arrives.
    pub fn add_helpers_later(&mut self) {
        self.add("helpers", "ffmpeg", "probed in the background: the \"report: [helpers] ffmpeg:\" line after this report");
    }

    /// Where the logs are: the folder, each named log (`("window log", path)`), and the newest
    /// crash file. Last, by the contract, so whoever reads the report's end finds them.
    pub fn add_logs(&mut self, folder: Option<&Path>, logs: &[(&str, Option<&Path>)], newest_crash: Option<&Path>) {
        let show = |p: Option<&Path>, none: &str| p.map_or_else(|| none.to_owned(), |p| mask_home(&p.display().to_string()));
        self.add("logs", "folder", show(folder, UNKNOWN));
        for (name, path) in logs {
            self.add("logs", name, show(*path, "none"));
        }
        self.add("logs", "newest crash file", show(newest_crash, "none"));
    }

    /// The report as text: a title, then each section's fields.
    pub fn text(&self) -> String {
        let mut s = String::from("diagnostic report\n");
        let mut section = "";
        for f in &self.fields {
            if f.section != section {
                section = &f.section;
                let _ = writeln!(s, "[{section}]");
            }
            let _ = writeln!(s, "  {}: {}", f.key, f.value);
        }
        s
    }

    /// The report as one JSON object: `{"<section>": {"<key>": "<value>", …}, …}`, in order.
    pub fn json(&self) -> String {
        let mut s = String::from("{");
        let mut section: Option<&str> = None;
        for f in &self.fields {
            if section != Some(f.section.as_str()) {
                if section.is_some() {
                    s.push_str("},");
                }
                section = Some(&f.section);
                let _ = write!(s, "\"{}\":{{", escape(&f.section));
            } else {
                s.push(',');
            }
            let _ = write!(s, "\"{}\":\"{}\"", escape(&f.key), escape(&f.value));
        }
        if section.is_some() {
            s.push('}');
        }
        s.push('}');
        s
    }

    /// Write the report into the log, one info line per field (`report: [section] key: value`),
    /// under `target`.
    pub fn log(&self, target: &str) {
        for f in &self.fields {
            log::info!(target: target, "report: [{}] {}: {}", f.section, f.key, f.value);
        }
    }
}
