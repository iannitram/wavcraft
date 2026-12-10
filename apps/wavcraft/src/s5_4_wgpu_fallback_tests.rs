//! S5.4 (#1697) locked tests: the `eframe::WgpuConfiguration` fallback and the startup graphics log.
//!
//! The builder adds two functions to `src/main.rs` beside `configure_graphics`:
//!
//!     fn pick_adapter(infos: &[eframe::wgpu::AdapterInfo]) -> Option<usize>
//!     fn log_selected_adapter(info: &eframe::wgpu::AdapterInfo)
//!
//! `pick_adapter` is the fallback order: hardware adapters first (any `DeviceType` but `Cpu`),
//! and among those DX12, then Vulkan, then GL; software (`Cpu`) adapters only when no hardware
//! one is left, in the same backend order; within one backend and kind, the first listed. Any
//! other backend (Metal, WebGPU, Noop) is never picked; `None` when nothing qualifies.
//! `log_selected_adapter` logs one line through the `log` crate (craft-log's logger) under the
//! `wavcraft` target at info or warn, so the default filter `warn,wavcraft=info` keeps it,
//! naming the adapter and its backend.
//!
//! `configure_graphics`, on Windows and Linux with `WGPU_BACKEND` unset, enables DX12 (Windows
//! only), Vulkan and GL and sets `native_adapter_selector` to a selector that picks with
//! `pick_adapter` and logs the pick with `log_selected_adapter`. A real `wgpu::Adapter` needs a
//! GPU, so the selector itself is checked by reading `src/main.rs` with comments and string
//! literals removed; everything else runs the code. No GPU, display, network or audio device is
//! touched.

use super::*;
use eframe::wgpu::{AdapterInfo, Backend, DeviceType};

fn adapter(name: &str, backend: Backend, kind: DeviceType) -> AdapterInfo {
    let mut info = AdapterInfo::new(kind, backend);
    info.name = name.to_owned();
    info
}

fn hw(name: &str, backend: Backend) -> AdapterInfo {
    adapter(name, backend, DeviceType::DiscreteGpu)
}

/// `pick_adapter` on `infos`, checking it left the list as it was.
fn pick(infos: &[AdapterInfo]) -> Option<usize> {
    let before = infos.to_vec();
    let got = pick_adapter(infos);
    assert_eq!(infos, before.as_slice(), "pick_adapter must not change the adapter list");
    got
}

#[cfg(any(windows, target_os = "linux"))]
#[test]
fn configure_graphics_enables_the_fallback_backends_and_a_selector() {
    // The issue: on Windows and Linux a broken DX12 or Vulkan driver falls back automatically
    // (DX12 -> Vulkan -> GL). Today Windows gets DX12 only and no selector; Linux gets no selector.
    assert!(std::env::var_os("WGPU_BACKEND").is_none(), "unset WGPU_BACKEND to run this test (it overrides the fallback on purpose)");
    let mut options = eframe::NativeOptions::default();
    configure_graphics(&mut options);
    let eframe::egui_wgpu::WgpuSetup::CreateNew(create) = &options.wgpu_options.wgpu_setup else {
        panic!("configure_graphics must keep WgpuSetup::CreateNew so wgpu creates the instance");
    };
    let backends = create.instance_descriptor.backends;
    let mut wanted = eframe::wgpu::Backends::VULKAN | eframe::wgpu::Backends::GL;
    if cfg!(windows) {
        wanted |= eframe::wgpu::Backends::DX12;
    }
    assert!(backends.contains(wanted), "enabled backends {backends:?} must include {wanted:?} for the DX12 -> Vulkan -> GL fallback");
    assert!(
        create.native_adapter_selector.is_some(),
        "configure_graphics must set native_adapter_selector so the pick follows DX12 -> Vulkan -> GL and is logged"
    );
}

#[test]
fn dx12_is_picked_first_then_vulkan_then_gl() {
    let all = [hw("gl card", Backend::Gl), hw("vk card", Backend::Vulkan), hw("dx card", Backend::Dx12)];
    assert_eq!(pick(&all), Some(2), "with DX12, Vulkan and GL adapters the DX12 one is used");
    // A broken DX12 driver: no DX12 adapter is listed, so Vulkan is used.
    let no_dx12 = [hw("gl card", Backend::Gl), hw("vk card", Backend::Vulkan)];
    assert_eq!(pick(&no_dx12), Some(1), "without a DX12 adapter the Vulkan one is used");
    // Broken DX12 and Vulkan drivers: GL is used.
    let gl_only = [hw("gl card", Backend::Gl)];
    assert_eq!(pick(&gl_only), Some(0), "without DX12 or Vulkan adapters the GL one is used");
    // Within one backend and kind, the first listed.
    let two_vulkan = [hw("first", Backend::Vulkan), hw("second", Backend::Vulkan)];
    assert_eq!(pick(&two_vulkan), Some(0));
}

#[test]
fn a_software_adapter_is_used_only_when_no_hardware_adapter_is_left() {
    // Windows always lists WARP (a DX12 CPU adapter); with the GPU's DX12 driver broken, the GPU's
    // Vulkan adapter must win over WARP, or the fallback lands on a software renderer.
    let warp_and_vulkan = [adapter("Microsoft Basic Render Driver", Backend::Dx12, DeviceType::Cpu), hw("vk card", Backend::Vulkan)];
    assert_eq!(pick(&warp_and_vulkan), Some(1));
    let only_software = [adapter("llvmpipe", Backend::Gl, DeviceType::Cpu), adapter("WARP", Backend::Dx12, DeviceType::Cpu)];
    assert_eq!(pick(&only_software), Some(1), "among software adapters the same DX12 -> Vulkan -> GL order holds");
}

#[test]
fn nothing_outside_the_fallback_chain_is_picked() {
    assert_eq!(pick(&[]), None);
    let other = [hw("metal", Backend::Metal), hw("noop", Backend::Noop), hw("webgpu", Backend::BrowserWebGpu)];
    assert_eq!(pick(&other), None, "only DX12, Vulkan and GL adapters are in the fallback chain");
}

#[test]
fn the_selected_adapter_and_backend_are_logged() {
    // The issue: log the selected graphics adapter and backend via craft-log on startup.
    let _log = craft_log::testing::capture();
    let info = adapter("Fallback Test GPU 4321", Backend::Vulkan, DeviceType::IntegratedGpu);
    log_selected_adapter(&info);
    let lines = craft_log::testing::captured();
    let line = lines
        .iter()
        .find(|l| l.contains("Fallback Test GPU 4321"))
        .unwrap_or_else(|| panic!("no log line names the selected adapter; captured: {lines:?}"));
    assert!(line.to_ascii_lowercase().contains("vulkan"), "the adapter log line must name the backend: {line}");
    // `<ts> <LEVEL> [<thread>] <target>: <message>`
    let mut words = line.split_whitespace();
    let level = words.nth(1).unwrap_or("");
    assert!(level == "INFO" || level == "WARN", "the line must be logged at info or warn so the default filter keeps it: {line}");
    let target = line.split("] ").nth(1).and_then(|rest| rest.split(": ").next()).unwrap_or("");
    assert!(target == "wavcraft" || target.starts_with("wavcraft::"), "the line must be under the wavcraft target, got {target:?}: {line}");
}

/// `src/main.rs` with comments and string literal contents removed, cut at its first
/// `#[cfg(test)]` (the test modules stay at the end of the file), so neither a comment, a string
/// nor test code can satisfy the source check.
fn main_rs_code() -> String {
    let src = include_str!("main.rs");
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < chars.len() {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            out.push(' ');
        } else if c == '\'' && next == Some('"') && chars.get(i + 2) == Some(&'\'') {
            out.push_str("' '");
            i += 3;
        } else if c == '"' {
            out.push('"');
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                i += if chars[i] == '\\' { 2 } else { 1 };
            }
            out.push('"');
            i += 1;
        } else {
            out.push(c);
            i += 1;
        }
    }
    match out.find("#[cfg(test)]") {
        Some(at) => out[..at].to_owned(),
        None => out,
    }
}

/// Calls of `name(` in `code` that are not its own `fn name(` definition.
fn calls(code: &str, name: &str) -> usize {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let needle = format!("{name}(");
    code.match_indices(&needle)
        .filter(|(at, _)| {
            let before = &code[..*at];
            if before.ends_with(ident) {
                return false; // a longer name, such as `my_pick_adapter(`
            }
            let before = before.trim_end();
            let is_definition = before.strip_suffix("fn").is_some_and(|rest| !rest.ends_with(ident));
            !is_definition
        })
        .count()
}

#[test]
fn the_selector_picks_with_pick_adapter_and_logs_the_pick() {
    // A real wgpu::Adapter needs a GPU, so the selector closure is checked in the source: outside
    // comments, strings and test code, main.rs sets native_adapter_selector and calls both helpers.
    let code = main_rs_code();
    assert!(code.contains("native_adapter_selector"), "src/main.rs code never sets native_adapter_selector");
    assert!(calls(&code, "pick_adapter") >= 1, "the adapter selector in src/main.rs must choose with pick_adapter");
    assert!(calls(&code, "log_selected_adapter") >= 1, "the adapter selector in src/main.rs must log the pick with log_selected_adapter");
}
