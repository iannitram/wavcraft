//! S5.4 (#1697) locked tests: the wgpu fallback and the startup graphics log.
//!
//! PM decision 2026-12-09: GL never shares a wgpu instance with DX12 or Vulkan, because wgpu
//! initialises an OpenGL instance for every enabled GL bit and that crashes some drivers before
//! the window appears. So the fallback is two launches:
//!
//! 1. `configure_graphics` (first attempt): on Windows, with `WGPU_BACKEND` unset, DX12 and Vulkan
//!    and never GL; on Linux, Vulkan and GL as today. Both set `native_adapter_selector`.
//! 2. Only if `eframe::run_native` returns an error for which `should_retry_with_gl` is true, main
//!    logs it with `log_gl_fallback`, builds fresh options, applies `configure_gl_fallback`
//!    (GL only, same selector) and calls `run_native` once more.
//!
//! A real `wgpu::Adapter` and a real failed launch need a GPU and a window, so the selector and
//! the retry in `main` are checked by reading `src/main.rs` with comments and string literals
//! removed; everything else runs the code. No GPU, display, network or audio device is touched.

use super::*;
use eframe::wgpu::{AdapterInfo, Backend, DeviceType};

#[path = "s5_4_wgpu_fallback_tests/logging_and_wiring.rs"]
mod logging_and_wiring;
#[path = "s5_4_wgpu_fallback_tests/selection.rs"]
mod selection;

/// Builds a synthetic `AdapterInfo` with the given name, backend, and device type.
pub(super) fn adapter(name: &str, backend: Backend, kind: DeviceType) -> AdapterInfo {
    let mut info = AdapterInfo::new(kind, backend);
    info.name = name.to_owned();
    info
}

/// Builds a discrete GPU `AdapterInfo`.
pub(super) fn hw(name: &str, backend: Backend) -> AdapterInfo {
    adapter(name, backend, DeviceType::DiscreteGpu)
}

/// `pick_adapter` on `infos`, checking it left the list as it was.
pub(super) fn pick(infos: &[AdapterInfo]) -> Option<usize> {
    let before = infos.to_vec();
    let got = pick_adapter(infos);
    assert_eq!(infos, before.as_slice(), "pick_adapter must not change the adapter list");
    got
}

/// Extracts `WgpuSetup::CreateNew` options or panics with the caller's label.
pub(super) fn create_new<'a>(options: &'a eframe::NativeOptions, who: &str) -> &'a eframe::egui_wgpu::WgpuSetupCreateNew {
    match &options.wgpu_options.wgpu_setup {
        eframe::egui_wgpu::WgpuSetup::CreateNew(create) => create,
        _ => panic!("{who} must keep WgpuSetup::CreateNew so wgpu creates the instance"),
    }
}

/// Builds a synthetic `eframe::Error::Wgpu` adapter-selection error.
pub(super) fn adapter_error(text: &str) -> eframe::Error {
    eframe::Error::Wgpu(eframe::egui_wgpu::WgpuError::CustomNativeAdapterSelectionError(text.to_owned()))
}
