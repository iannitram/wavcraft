//! WavCraft: a single-file waveform editor on SoundCraft's engine.
//!
//! `wavcraft [--session-dir DIR] [--reset-preferences] [FILE]` opens the window, with FILE loaded if given.
//! `--version` prints the version and the build's commit hash, then exits.
//! `--session-dir` sets the folder opened files' session stores go in, for this run (over the
//! `WAVCRAFT_SESSION_DIR` environment variable and the setting made with File › Session Folder…).

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
// A release build is a windowed app: no console window behind it on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod allocator;
mod app;
mod batch_panel;
mod cd_ui;
mod check_panel;
mod cli;
mod confirm_delete;
mod control;
mod convert_ui;
mod diagnostics_panel;
mod dialog;
mod display;
mod doclist;
mod effect_bodies;
mod effect_dialog;
mod effect_frame;
mod effect_preview;
mod empty_run;
mod faces;
mod fade_drag;
mod files;
mod float_size;
mod freq_panel;
mod icon;
mod input_monitor;
mod markers_panel;
mod match_ui;
mod menu_edges;
mod menu_keys;
mod menus;
mod meta_labels;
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
mod rack_panel;
mod rec_input;
mod recording;
mod recovery;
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

#[path = "main_boot/cli_run.rs"]
mod cli_run;
#[path = "main_boot/graphics.rs"]
mod graphics;
#[path = "main_boot/headless.rs"]
mod headless;
#[path = "main_boot/window.rs"]
mod window;

use graphics::{graphics_fallback_applies, log_gl_fallback, log_selected_adapter, pick_adapter, should_retry_with_gl};
pub(crate) use window::{Args, parse_args};
use window::{app_creator, viewport_builder};

/// Entry point: runs headless CLI subcommands or launches the native GUI with GL fallback retry.
fn main() -> eframe::Result {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    allocator::configure();
    let Args { file, session_dir, reset_preferences } = cli_run::parse_window_or_run_cli();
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

/// Formats the `--version` output line embedding the package version and commit hash.
fn version_line() -> String {
    format!("wavcraft {} (commit {})", env!("CARGO_PKG_VERSION"), env!("WAVCRAFT_COMMIT"))
}

/// First-launch graphics setup: keeps GL out of the Windows wgpu instance and sets the adapter selector.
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

/// GL fallback retry configuration: a fresh wgpu instance with the GL bit alone and the same selector.
fn configure_gl_fallback(options: &mut eframe::NativeOptions) {
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(create) = &mut options.wgpu_options.wgpu_setup {
        create.instance_descriptor.backends = eframe::wgpu::Backends::GL;
        create.native_adapter_selector = Some(std::sync::Arc::new(select_graphics_adapter));
    }
}

/// Selects the first adapter in DX12 -> Vulkan -> GL order via [`pick_adapter`] and logs the pick.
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

#[cfg(test)]
#[path = "s5_4_wgpu_fallback_tests.rs"]
mod s5_4_wgpu_fallback_tests;
#[cfg(test)]
#[path = "main_boot/tests.rs"]
mod tests;
