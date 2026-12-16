//! WavCraft: a single-file waveform editor on SoundCraft's engine.
//!
//! `wavcraft [--session-dir DIR] [--reset-preferences] [FILE]` opens the window, with FILE loaded if given.
//! `--version` prints the version and the build's commit hash, then exits.
//! `--session-dir` sets the folder opened files' session stores go in, for this run (over the
//! `WAVCRAFT_SESSION_DIR` environment variable and the setting made with File › Session Folder…).

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
// A release build is a windowed app: no console window behind it on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod batch_panel;
mod cd_ui;
mod check_panel;
mod cli;
mod control;
mod convert_ui;
mod diagnostics_panel;
mod display;
mod doclist;
mod effect_bodies;
mod effect_dialog;
mod effect_frame;
mod effect_preview;
#[allow(dead_code)]
mod faces;
mod fade_drag;
mod files;
mod freq_panel;
mod icon;
mod input_monitor;
mod markers_panel;
mod match_ui;
mod menus;
mod meters_ui;
mod mixer;
mod mixpaste;
mod mt_rack;
mod multitrack_ui;
mod noise_reduction_ui;
mod notices;
mod oscb;
mod parametric_eq_ui;
mod player;
mod playlist_panel;
mod rec_input;
mod recording;
// Not called yet: the Reveal in file manager menu item will use it.
mod rack_panel;
mod recovery;
#[allow(dead_code)]
mod reveal;
mod selflog;
mod shortcut_editor;
mod spectrum;
mod statspanel;
mod theme;
mod transcript_panel;
mod transcript_run;
mod v1;
mod video;
mod wheel;
#[cfg(windows)]
mod win_acl;

use std::ffi::OsString;
use std::path::PathBuf;

fn main() -> eframe::Result {
    // Scan worker (f128): report one VST3 bundle on standard output and exit; no window, no log.
    {
        let mut raw = std::env::args_os().skip(1);
        if raw.next().is_some_and(|a| a == wavcraft_core::vst3::WORKER_FLAG) {
            if let Some(bundle) = raw.next() {
                use std::io::Write;
                let text = wavcraft_core::vst3::worker_lines(std::path::Path::new(&bundle));
                let mut out = std::io::stdout();
                let _ = out.write_all(text.as_bytes());
                let _ = out.flush();
            }
            std::process::exit(0);
        }
    }
    let command = match cli::parse(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(reason) => exit_error(reason),
    };
    if let cli::Command::Version = &command {
        use std::io::Write;
        let mut out = std::io::stdout();
        let _ = writeln!(out, "wavcraft {} (commit {})", env!("CARGO_PKG_VERSION"), env!("WAVCRAFT_COMMIT"));
        let _ = out.flush();
        std::process::exit(0);
    }
    if let cli::Command::Help(usage) = &command {
        use std::io::Write;
        let mut out = std::io::stdout();
        let _ = writeln!(out, "{usage}");
        let _ = out.flush();
        std::process::exit(0);
    }
    if let cli::Command::Convert { input, output, bits, session_dir } = &command {
        match convert(input, output, *bits, session_dir.clone().unwrap_or_else(conversion_sessions_dir)) {
            Ok(()) => std::process::exit(0),
            Err(reason) => exit_error(reason),
        }
    }
    if let cli::Command::Mcp { attach } = &command {
        match serve_mcp(*attach) {
            Ok(()) => std::process::exit(0),
            Err(reason) => exit_error(reason),
        }
    }
    if let cli::Command::Inspect { file, session_dir } = &command {
        match inspect(file, session_dir.clone().unwrap_or_else(conversion_sessions_dir)) {
            Ok(text) => {
                use std::io::Write;
                let mut out = std::io::stdout();
                let _ = out.write_all(text.as_bytes());
                let _ = out.flush();
                std::process::exit(0)
            }
            Err(reason) => exit_error(reason),
        }
    }
    if let cli::Command::Run { script, file, out, session_dir } = &command {
        match run_script_file(script, file.as_deref(), out.as_deref(), session_dir.clone().unwrap_or_else(conversion_sessions_dir)) {
            Ok(()) => std::process::exit(0),
            Err(reason) => exit_error(reason),
        }
    }
    let cli::Command::Window(Args { file, session_dir, reset_preferences }) = command else {
        exit_error("command is not implemented yet".to_owned());
    };
    selflog::install();
    let mut options = eframe::NativeOptions { viewport: viewport_builder().with_drag_and_drop(true), ..Default::default() };
    configure_graphics(&mut options);
    let first = eframe::run_native("WavCraft", options, app_creator(file.clone(), session_dir.clone(), reset_preferences));
    match first {
        // PM decision 2026-12-09: GL never shares a wgpu instance with DX12 or Vulkan, so the GL
        // retry is a second launch with a GL-only instance, once, and only for a graphics error.
        Err(e) if graphics_fallback_applies() && should_retry_with_gl(&e) => {
            log_gl_fallback(&e);
            let mut retry = eframe::NativeOptions { viewport: viewport_builder().with_drag_and_drop(true), ..Default::default() };
            configure_gl_fallback(&mut retry);
            eframe::run_native("WavCraft", retry, app_creator(file, session_dir, reset_preferences))
        }
        other => other,
    }
}

/// The app creator for `eframe::run_native`. The closure is `FnOnce`, so the GL retry in `main`
/// builds a second one from here.
fn app_creator(file: Option<PathBuf>, session_dir: Option<PathBuf>, reset_preferences: bool) -> eframe::AppCreator<'static> {
    Box::new(move |cc| {
        let open_empty = file.is_none();
        let mut app = app::WaveApp::new(cc, file, session_dir, reset_preferences);
        if open_empty {
            app.apply_startup_view();
        }
        Ok(Box::new(app))
    })
}

fn viewport_builder() -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_app_id(icon::APP_ID)
        .with_title("WavCraft")
        .with_icon(std::sync::Arc::new(icon::window_icon()))
        .with_inner_size([1280.0, 720.0])
        .with_min_inner_size([640.0, 360.0])
}

fn exit_error(reason: String) -> ! {
    use std::io::Write;
    let _ = writeln!(std::io::stderr(), "{reason}");
    std::process::exit(2)
}

fn conversion_sessions_dir() -> PathBuf {
    std::env::var_os("WAVCRAFT_SESSION_DIR").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("wavcraft-sessions"))
}

fn convert(input: &std::path::Path, output: &std::path::Path, bits: Option<u16>, sessions: PathBuf) -> Result<(), String> {
    use wavcraft_automation::{Backend, Request, SaveArgs, headless::Headless};
    use wavcraft_core::save::SampleType;
    let ty = bits.map(|b| match b {
        16 => SampleType::Int16,
        24 => SampleType::Int24,
        _ => SampleType::Int32,
    });
    let mut backend = Headless::new(sessions);
    backend.execute(&Request::Open(input.to_path_buf()))?;
    backend.execute(&Request::Save { path: Some(output.to_path_buf()), args: SaveArgs { ty, ..SaveArgs::default() } })?;
    Ok(())
}

/// `wavcraft inspect <file>`: the file's Properties rows, one `Key: value` line each. The document is
/// dropped when this returns, which removes its session folder.
fn inspect(file: &std::path::Path, sessions: PathBuf) -> Result<String, String> {
    use std::fmt::Write as _;
    use wavcraft_core::{Document, io::OpenOptions};
    let opts = OpenOptions { sessions_root: Some(sessions), ..Default::default() };
    let doc =
        Document::open_in(file, &opts, &mut |_| {}, &std::sync::atomic::AtomicBool::new(false)).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut text = String::new();
    for (key, value) in doc.properties() {
        let _ = writeln!(text, "{key}: {value}");
    }
    Ok(text)
}

/// `wavcraft run <script> <file> [-o <out>]`: open `file` headless, run the script text on it, and save to
/// `out` only when every line passed. With no `out` the script is only checked and nothing is written.
/// The document is dropped when this returns, which removes its session folder.
fn run_script_file(script: &std::path::Path, file: Option<&std::path::Path>, out: Option<&std::path::Path>, sessions: PathBuf) -> Result<(), String> {
    use wavcraft_automation::{Backend, Request, SaveArgs, headless::Headless};
    let Some(file) = file else {
        return Err("usage: wavcraft run <script> <file> [-o <out>]".to_owned());
    };
    let text = std::fs::read_to_string(script).map_err(|e| format!("{}: {e}", script.display()))?;
    let mut backend = Headless::new(sessions);
    backend.execute(&Request::Open(file.to_path_buf()))?;
    backend.run_script(&text)?;
    if let Some(out) = out {
        backend.execute(&Request::Save { path: Some(out.to_path_buf()), args: SaveArgs::default() })?;
    }
    Ok(())
}

/// `wavcraft mcp`: answer MCP lines on standard input over a headless engine; `mcp --attach`: over the
/// running app's control port (`WAVCRAFT_CONTROL_PORT`). The connection is made before any line is read,
/// so a missing port fails at once.
fn serve_mcp(attach: bool) -> Result<(), String> {
    if attach {
        let mut backend = wavcraft_automation::remote::Remote::from_env().map_err(|e| e.to_string())?;
        serve(&mut backend)
    } else {
        let mut backend = wavcraft_automation::headless::Headless::new(conversion_sessions_dir());
        serve(&mut backend)
    }
}

/// One MCP reply per input line, flushed as it is written; the end of standard input ends the loop.
fn serve(backend: &mut impl wavcraft_automation::Backend) -> Result<(), String> {
    use std::io::{BufRead, Write};
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if let Some(reply) = wavcraft_automation::mcp::handle(&line, backend) {
            writeln!(out, "{reply}").map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Whether wavcraft manages the graphics fallback itself: Windows or Linux, and `WGPU_BACKEND`
/// (which overrides the backends on purpose) is unset.
fn graphics_fallback_applies() -> bool {
    cfg!(any(windows, target_os = "linux")) && std::env::var_os("WGPU_BACKEND").is_none()
}

/// The first launch's graphics configuration, on Windows and Linux unless `WGPU_BACKEND` says
/// otherwise. PM decision 2026-12-09: GL never shares a wgpu instance with DX12 or Vulkan, because
/// wgpu initialises an OpenGL instance for every enabled GL bit and that crashes some drivers
/// before the window appears. So Windows gets DX12 + Vulkan and no GL; Linux keeps the backends
/// egui-wgpu sets (Vulkan + GL today). Both set the selector, which picks the first adapter in the
/// DX12 -> Vulkan -> GL order (hardware before software) and logs it; when none qualifies it fails
/// with the reason, and `main` retries once with [`configure_gl_fallback`].
fn configure_graphics(options: &mut eframe::NativeOptions) {
    if graphics_fallback_applies()
        && let eframe::egui_wgpu::WgpuSetup::CreateNew(create) = &mut options.wgpu_options.wgpu_setup
    {
        if cfg!(windows) {
            create.instance_descriptor.backends = eframe::wgpu::Backends::DX12 | eframe::wgpu::Backends::VULKAN;
        }
        create.native_adapter_selector = Some(std::sync::Arc::new(select_graphics_adapter));
    }
}

/// The GL retry's configuration: a fresh instance with the GL bit alone (PM decision 2026-12-09:
/// GL never shares a wgpu instance with DX12 or Vulkan), and the same selector as the first
/// launch, so the GL adapter it lands on is logged.
fn configure_gl_fallback(options: &mut eframe::NativeOptions) {
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(create) = &mut options.wgpu_options.wgpu_setup {
        create.instance_descriptor.backends = eframe::wgpu::Backends::GL;
        create.native_adapter_selector = Some(std::sync::Arc::new(select_graphics_adapter));
    }
}

/// Whether a failed first launch is worth the GL retry: only a graphics error
/// (`eframe::Error::Wgpu`, such as the selector's "no adapter" or no usable surface format).
/// Anything else, such as `AppCreation`, happened after graphics came up, and a GL relaunch
/// would not help.
fn should_retry_with_gl(error: &eframe::Error) -> bool {
    matches!(error, eframe::Error::Wgpu(_))
}

/// One `warn!` line under the `wavcraft` target naming the first launch's error and the GL retry.
fn log_gl_fallback(error: &eframe::Error) {
    log::warn!(target: "wavcraft", "the first graphics launch failed ({error}); retrying once with OpenGL (GL) only");
}

/// The `native_adapter_selector`: map every adapter to its info, pick the first in the
/// DX12 -> Vulkan -> GL order with [`pick_adapter`], log the pick, and fail with the reason when
/// no adapter in the chain qualifies.
fn select_graphics_adapter(
    adapters: &[eframe::wgpu::Adapter],
    _surface: Option<&eframe::wgpu::Surface<'_>>,
) -> Result<eframe::wgpu::Adapter, String> {
    let infos: Vec<eframe::wgpu::AdapterInfo> = adapters.iter().map(|adapter| adapter.get_info()).collect();
    match pick_adapter(&infos) {
        Some(at) => {
            log_selected_adapter(&infos[at]);
            Ok(adapters[at].clone())
        }

        None => Err("no DX12, Vulkan or GL graphics adapter is available; the graphics driver may be missing or broken".to_owned()),
    }
}

/// The fallback order over the enumerated adapters: hardware adapters (any `DeviceType` but `Cpu`)
/// first, and among those DX12, then Vulkan, then GL; software (`Cpu`) adapters, such as WARP or
/// llvmpipe, only when no hardware one is left, in the same backend order. Within one backend and
/// kind the first listed wins. Metal, WebGPU and Noop are never picked; `None` when nothing
/// qualifies. The list is left as it is.
fn pick_adapter(infos: &[eframe::wgpu::AdapterInfo]) -> Option<usize> {
    use eframe::wgpu::{Backend, DeviceType};
    for hardware in [true, false] {
        for backend in [Backend::Dx12, Backend::Vulkan, Backend::Gl] {
            if let Some(at) = infos.iter().position(|info| info.backend == backend && (info.device_type != DeviceType::Cpu) == hardware) {
                return Some(at);
            }
        }
    }
    None
}

/// One `info` line under the `wavcraft` target naming the selected adapter and its backend, so the
/// default filter `warn,wavcraft=info` keeps it (egui-wgpu's own adapter line is under `egui_wgpu`
/// and is dropped).
fn log_selected_adapter(info: &eframe::wgpu::AdapterInfo) {
    log::info!(target: "wavcraft", "graphics adapter: {} ({})", info.name, info.backend);
}

/// The command line.
#[derive(Debug, Default, PartialEq, Eq)]
struct Args {
    file: Option<PathBuf>,
    session_dir: Option<PathBuf>,
    /// `--reset-preferences`: move the settings file aside and start with the defaults.
    reset_preferences: bool,
}

/// `[--session-dir DIR | --session-dir=DIR] [--reset-preferences] [FILE]`, in any order. The first other argument is
/// the file; anything after it is ignored.
fn parse_args(args: impl IntoIterator<Item = OsString>) -> Args {
    let mut out = Args::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy();
        if text == "--session-dir" {
            out.session_dir = args.next().map(PathBuf::from);
        } else if text == "--reset-preferences" {
            out.reset_preferences = true;
        } else if let Some(dir) = text.strip_prefix("--session-dir=") {
            out.session_dir = Some(PathBuf::from(dir));
        } else if out.file.is_none() {
            out.file = Some(PathBuf::from(arg));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Args {
        parse_args(a.iter().map(OsString::from))
    }

    #[test]
    fn the_session_dir_flag_and_the_file_in_any_order() {
        let both = Args { file: Some("a.wav".into()), session_dir: Some("D:/s".into()), reset_preferences: false };
        assert_eq!(args(&["--session-dir", "D:/s", "a.wav"]), both);
        assert_eq!(args(&["a.wav", "--session-dir=D:/s"]), both);
        assert_eq!(args(&["a.wav"]), Args { file: Some("a.wav".into()), ..Args::default() });
        assert_eq!(args(&[]), Args::default());
        assert_eq!(args(&["--session-dir"]), Args::default());
        assert!(args(&["--reset-preferences", "a.wav"]).reset_preferences);
        assert!(!args(&["a.wav"]).reset_preferences);
    }

    #[test]
    fn viewport_sets_app_id_and_icon() {
        let vp = viewport_builder();
        assert_eq!(vp.app_id.as_deref(), Some("app.wavcraft.WavCraft"));
        assert!(vp.icon.is_some());
    }
}

#[cfg(test)]
#[path = "s5_4_wgpu_fallback_tests.rs"]
mod s5_4_wgpu_fallback_tests;
