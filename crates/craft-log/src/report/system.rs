//! Operating system, processor, memory, graphical session and locale probes.

use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use super::UNKNOWN;
use super::helpers::first_line_of;

/// Where an app that knows the machine's memory without `/proc` (Windows, macOS) tells the report:
/// (total, available) in bytes.
static MEMORY: std::sync::OnceLock<MemoryReader> = std::sync::OnceLock::new();

/// Reads the machine's (total, available) memory in bytes ([`set_memory_reader`]).
pub type MemoryReader = fn() -> Option<(u64, u64)>;

/// Give the report a reader for the machine's (total, available) memory in bytes, for systems
/// without `/proc/meminfo` (EffectCraft: its sysmem crate; PhotoCraft: winsafe). Once; later calls
/// are ignored.
pub fn set_memory_reader(read: MemoryReader) {
    let _ = MEMORY.set(read);
}

pub(super) fn read_memory() -> Option<(u64, u64)> {
    MEMORY.get().and_then(|f| f())
}

/// Bytes as the report shows memory: `"62.5 GiB"`.
pub fn gib(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / 1_073_741_824.0)
}

/// Windows: the processor as the system names it (`PROCESSOR_IDENTIFIER`, for example "AMD64
/// Family 26 Model 112 Stepping 0, AuthenticAMD"), else empty (the report shows "unknown").
pub fn windows_processor(env: &dyn Fn(&str) -> Option<String>) -> String {
    env("PROCESSOR_IDENTIFIER").map(|v| v.trim().to_owned()).unwrap_or_default()
}

/// Windows: the version in `ver`'s output ("Microsoft Windows [Version 10.0.26100.4652]" gives
/// "Windows 10.0.26100.4652"), else `None`.
pub fn windows_version(ver: &str) -> Option<String> {
    let v = ver.split("[Version ").nth(1)?.split(']').next()?.trim();
    (!v.is_empty()).then(|| format!("Windows {v}"))
}

/// Windows: the operating system's version is read by `cmd /c ver` on a background thread (a
/// child process, so never in the way of a start) and logged when it arrives as
/// `report: [system] operating system: …`; the report's field says so. `None` elsewhere, or when
/// no thread could be started.
pub(super) fn windows_version_in_background(target: &'static str) -> Option<String> {
    std::thread::Builder::new()
        .name("craft-windows-version".into())
        .spawn(move || {
            let line = first_line_of(Path::new("cmd"), &["/c", "ver"], Duration::from_secs(3)).ok().and_then(|o| windows_version(&o));
            log::info!(target: target, "report: [system] operating system: {}", line.as_deref().unwrap_or(UNKNOWN));
        })
        .ok()?;
    Some("Windows (version read in the background: the \"report: [system] operating system:\" line after this report)".to_owned())
}

pub(super) fn read(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// `PRETTY_NAME` from `/etc/os-release` text, else `NAME VERSION_ID`, with `BUILD_ID` and
/// `VARIANT_ID` added when present (SteamOS puts its build there).
pub fn os_name(os_release: &str) -> String {
    let field = |k: &str| {
        os_release.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(|v| v.trim().trim_matches('"').to_owned()).filter(|v| !v.is_empty())
    };
    let mut name = field("PRETTY_NAME").or_else(|| Some(format!("{} {}", field("NAME")?, field("VERSION_ID").unwrap_or_default()).trim().to_owned()));
    if let Some(n) = &mut name {
        if let Some(v) = field("VERSION_ID").filter(|v| !n.contains(v.as_str())) {
            let _ = write!(n, " {v}");
        }
        if let Some(b) = field("BUILD_ID") {
            let _ = write!(n, " (build {b})");
        }
        if let Some(v) = field("VARIANT_ID") {
            let _ = write!(n, " [{v}]");
        }
    }
    name.unwrap_or_default()
}

/// The first `model name` (x86) or `Model`/`Hardware` (ARM) in `/proc/cpuinfo` text.
pub fn cpu_model(cpuinfo: &str) -> String {
    ["model name", "Model", "Hardware"]
        .iter()
        .find_map(|k| cpuinfo.lines().find_map(|l| l.split_once(':').filter(|(a, _)| a.trim() == *k).map(|(_, v)| v.trim().to_owned())))
        .unwrap_or_default()
}

/// (total, available) from `/proc/meminfo` text, as `"62.5 GiB"`.
pub fn meminfo(text: &str) -> (String, String) {
    let kib = |k: &str| -> Option<u64> {
        text.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')).and_then(|v| v.split_whitespace().next()?.parse().ok())
    };
    let gib = |v: Option<u64>| v.map(|k| format!("{:.1} GiB", k as f64 / 1_048_576.0)).unwrap_or_default();
    (gib(kib("MemTotal")), gib(kib("MemAvailable")))
}

/// The graphical session from the environment `env` reads: Game Mode (gamescope) when Steam's
/// game UI is running, else the session type and the desktop (`wayland, KDE`), else "unknown".
pub fn session(env: &dyn Fn(&str) -> Option<String>) -> String {
    let set = |k: &str| env(k).filter(|v| !v.is_empty());
    let desktop = set("XDG_CURRENT_DESKTOP");
    let gamescope = desktop.as_deref().is_some_and(|d| d.to_ascii_lowercase().contains("gamescope")) || set("GAMESCOPE_WAYLAND_DISPLAY").is_some();
    if set("SteamGamepadUI").is_some_and(|v| v != "0") || gamescope {
        return "SteamOS Game Mode (gamescope)".into();
    }
    let kind = set("XDG_SESSION_TYPE").or_else(|| set("WAYLAND_DISPLAY").map(|_| "wayland".into())).or_else(|| set("DISPLAY").map(|_| "x11".into()));
    match (kind, desktop) {
        (Some(k), Some(d)) => format!("{k}, {d}"),
        (Some(k), None) => k,
        (None, Some(d)) => d,
        (None, None) if cfg!(windows) => "Windows".into(),
        (None, None) => UNKNOWN.into(),
    }
}

/// `LC_ALL`, else `LANG`, else "unknown".
pub fn locale(env: &dyn Fn(&str) -> Option<String>) -> String {
    ["LC_ALL", "LANG"].iter().find_map(|k| env(k).filter(|v| !v.is_empty())).unwrap_or_else(|| UNKNOWN.into())
}
