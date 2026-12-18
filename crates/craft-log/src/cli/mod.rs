//! The command-line programs' logger: one shared file per app, `<dir>/<app>-cli.log`, appended to
//! by every run (one check starts hundreds of short runs), with the process id in every line; a
//! 16 MiB cap with one earlier file kept. Standard error stays as quiet as it was unless
//! `CRAFT_LOG_STDERR=1`, so a command's output does not change.

mod file;
mod logger;
mod secrets;

#[cfg(test)]
mod tests;

use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;

use log::LevelFilter;

use crate::App;
use crate::filter::{self, Filter};

pub(crate) use file::nonblocking;
pub use file::{ERROR_ROOM_BYTES, LOCK_STALE, MAX_FILE_BYTES, RUN_ROOM_BYTES, file_name, open, open_append, too_full};
pub use logger::CliLogger;
pub use secrets::{HIDDEN, MIN_ENV_SECRET, env_secret_values, mask_args, mask_args_checked};

static CLI: OnceLock<CliLogger> = OnceLock::new();

/// `text` with the installed command-line logger's secret values hidden (for text that leaves
/// the process another way, a crash file's panic message). Unchanged without one.
pub fn hide_secrets(text: &str) -> String {
    installed().map_or_else(|| text.to_owned(), |l| l.hide_secrets(text).into_owned())
}

/// Install the command-line logger for `app`, writing to `<log_dir>/<app>-cli.log` (no file when
/// `log_dir` is `None` or unusable). Logs the build line and the command line first.
///
/// `secret_args` names the arguments whose values are never logged (`&["--control-token"]`):
/// `--control-token <value>` and `--control-token=<value>` show the value as `***`, and so does
/// every later line it appears in, in the file (text or JSON), in the copy on standard error, and in
/// a failing run's error. Returns `None` when another logger was installed first.
pub fn install(app: &App, log_dir: Option<&Path>, secret_args: &[&str]) -> Option<&'static CliLogger> {
    install_checked(app, log_dir, secret_args, &|_| false)
}

/// [`install`], with the app's own test of an argument that is a secret wherever it stands
/// (PhotoCraft's control token: exactly 64 hex digits). Beyond `secret_args` and `looks_secret`,
/// every run also hides a password in a URL's user part (`https://sam:***@host/`) and any
/// argument or later text equal to the value of a secret environment switch ([`env_secret_values`]).
pub fn install_checked(app: &App, log_dir: Option<&Path>, secret_args: &[&str], looks_secret: &dyn Fn(&str) -> bool) -> Option<&'static CliLogger> {
    let (spec, source) = filter::spec_from_env(app.ours, app.default_filter);
    let filter = Filter::parse(&spec);
    let max = filter.max().max(LevelFilter::Info);
    let stderr = matches!(std::env::var("CRAFT_LOG_STDERR").ok().as_deref().map(str::trim), Some("1" | "true" | "yes"));
    let file = log_dir.and_then(|d| open(d, app.name).ok());
    let args: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    let vars: Vec<(String, String)> =
        std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.to_string_lossy().into_owned()))).collect();
    let (shown, secrets) = mask_args_checked(&args, secret_args, looks_secret, &env_secret_values(&vars));
    let logger = CLI.get_or_init(|| CliLogger::new(filter, filter::json_from_env(), stderr, file).with_secrets(secrets));
    log::set_logger(logger).ok()?;
    log::set_max_level(max);
    logger.write(log::Level::Info, app.name, &app.build_line());
    let command_line = crate::report::mask_home(&shown.join(" "));
    logger.write(log::Level::Info, app.name, &format!("command line: {command_line}; log filter \"{spec}\" from {}", source.name()));
    crate::set_log_path(logger.path().map(Path::to_path_buf));
    crate::stall::start(app.name);
    Some(logger)
}

/// The installed command-line logger, if any.
pub fn installed() -> Option<&'static CliLogger> {
    CLI.get()
}

/// A command is about to exit with an error: log `reason` at error (so the log holds why), then
/// [`report_failure`].
pub fn failed(app: &App, reason: &str) {
    if installed().is_some() {
        log::error!(target: app.name, "{reason}");
    }
    report_failure();
}

/// For a command that is about to exit with an error: flush, and print `log: <path>` as the last
/// line on standard error, so whoever reads the failure knows where the reasons are. Prints
/// nothing when no log file is open.
pub fn report_failure() {
    let Some(logger) = installed() else { return };
    log::Log::flush(logger);
    if let Some(p) = logger.path() {
        // not eprintln!, which panics (exit 101) when standard error is full or closed
        let _ = writeln!(std::io::stderr(), "log: {}", p.display());
    }
}
