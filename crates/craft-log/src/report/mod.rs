//! The diagnostic report (contract B): ordered `(section, key, value)` lines, rendered as text and
//! as JSON, written at the top of a log and printed by `<app>-cli diagnostics`.
//!
//! craft-log fills the fields every app shares, from what Linux shows in `/proc`, `/etc` and the
//! environment (no dependencies, nothing run but `ffmpeg -version`); the app adds its own sections
//! (graphics, video, screens, folders, the previous run) in between. Every value is a string, and
//! a field nobody could read says "unknown" rather than going missing. The home folder is shown as
//! `~` everywhere ([`mask_home`]). On other systems the Linux-only fields read "unknown".
//!
//! The order, which the app keeps by calling these in turn:
//! [`Report::new`] (app, system, processor, memory) → the app's graphics, video, screens and
//! folders → [`Report::add_switches`] → [`Report::add_helpers`] → the app's previous run →
//! [`Report::add_logs`], last, so the report ends with where the logs are.

mod files;
mod helpers;
mod privacy;
mod render;
mod system;

#[cfg(test)]
mod tests;

#[cfg(test)]
#[allow(unused_imports)]
use std::path::Path;

use crate::App;

pub use files::{created, last_line_with, modified, newest_file};
pub use helpers::{ffmpeg_helper, find_on_path, first_line_of, log_helpers_in_background, probe_in_background};
pub use privacy::{SECRET_SET, home_folders, is_secret_name, mask_home, mask_homes, mask_with, switches};
pub use system::{MemoryReader, cpu_model, gib, locale, meminfo, os_name, session, set_memory_reader, windows_processor, windows_version};

/// What a field says when it could not be read.
pub const UNKNOWN: &str = "unknown";

/// One field: its section, its name and its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub section: String,
    pub key: String,
    pub value: String,
}

/// The report: fields in the order they were added.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    fields: Vec<Field>,
}

impl Report {
    /// An empty report (the app's tests use this; programs use [`Report::new`]).
    pub fn empty() -> Report {
        Report::default()
    }

    /// A report holding the fields craft-log gathers first: the app and its build, the system,
    /// the processor and memory.
    pub fn new(app: &App) -> Report {
        let mut r = Report::empty();
        r.add("app", "name", app.name);
        r.add("app", "version", app.version);
        r.add("app", "commit", format!("{}{}", crate::BUILD_COMMIT, crate::BUILD_TREE));
        r.add("app", "build profile", crate::BUILD_PROFILE);
        r.add("app", "built on", crate::BUILD_DATE);
        r.add("app", "runs from", std::env::current_exe().map(|p| mask_home(&p.display().to_string())).unwrap_or_default());
        let windows = cfg!(windows).then(|| system::windows_version_in_background(app.name)).flatten();
        r.add("system", "operating system", system::read("/etc/os-release").map(|t| os_name(&t)).or(windows).unwrap_or_default());
        r.add("system", "kernel", system::read("/proc/sys/kernel/osrelease").map(|t| t.trim().to_owned()).unwrap_or_default());
        r.add("system", "architecture", format!("{} {}", std::env::consts::OS, std::env::consts::ARCH));
        r.add("system", "session", session(&|k| std::env::var(k).ok()));
        r.add("system", "locale", locale(&|k| std::env::var(k).ok()));
        r.add("processor", "model", system::read("/proc/cpuinfo").map(|t| cpu_model(&t)).unwrap_or_else(|| windows_processor(&|k| std::env::var(k).ok())));
        r.add("processor", "threads", std::thread::available_parallelism().map(|n| n.to_string()).unwrap_or_default());
        let mem = system::read("/proc/meminfo").map(|t| meminfo(&t)).or_else(|| system::read_memory().map(|(t, a)| (gib(t), gib(a)))).unwrap_or_default();
        r.add("memory", "total", mem.0);
        r.add("memory", "available", mem.1);
        r
    }

    /// Add a field. An empty value reads "unknown"; a key already in the section gets " 2", " 3"…
    pub fn add(&mut self, section: &str, key: &str, value: impl Into<String>) {
        let value = value.into();
        let value = if value.trim().is_empty() { UNKNOWN.to_owned() } else { value };
        let taken = |k: &str| self.fields.iter().any(|f| f.section == section && f.key == k);
        let mut unique = key.to_owned();
        let mut n = 1;
        while taken(&unique) {
            n += 1;
            unique = format!("{key} {n}");
        }
        self.fields.push(Field { section: section.to_owned(), key: unique, value });
    }

    /// The fields, in order.
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// The value of `section`/`key`, if present.
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.fields.iter().find(|f| f.section == section && f.key == key).map(|f| f.value.as_str())
    }
}
