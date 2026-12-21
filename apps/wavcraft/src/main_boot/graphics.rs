//! Graphics adapter selection order, retry eligibility, and startup adapter logging for S5.4.

/// Whether wavcraft manages the graphics fallback itself: Windows or Linux, and `WGPU_BACKEND`
/// (which overrides the backends on purpose) is unset.
pub(super) fn graphics_fallback_applies() -> bool {
    cfg!(any(windows, target_os = "linux")) && std::env::var_os("WGPU_BACKEND").is_none()
}

/// Whether a failed first launch is worth the GL retry: only a graphics error
/// (`eframe::Error::Wgpu`, such as the selector's "no adapter" or no usable surface format).
/// Anything else, such as `AppCreation`, happened after graphics came up, and a GL relaunch
/// would not help.
pub(super) fn should_retry_with_gl(error: &eframe::Error) -> bool {
    matches!(error, eframe::Error::Wgpu(_))
}

/// One `warn!` line under the `wavcraft` target naming the first launch's error and the GL retry.
pub(super) fn log_gl_fallback(error: &eframe::Error) {
    log::warn!(target: "wavcraft", "the first graphics launch failed ({error}); retrying once with OpenGL (GL) only");
}

/// The fallback order over the enumerated adapters: hardware adapters (any `DeviceType` but `Cpu`)
/// first, and among those DX12, then Vulkan, then GL; software (`Cpu`) adapters, such as WARP or
/// llvmpipe, only when no hardware one is left, in the same backend order. Within one backend and
/// kind the first listed wins. Metal, WebGPU and Noop are never picked; `None` when nothing
/// qualifies. The list is left as it is.
pub(super) fn pick_adapter(infos: &[eframe::wgpu::AdapterInfo]) -> Option<usize> {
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
pub(super) fn log_selected_adapter(info: &eframe::wgpu::AdapterInfo) {
    log::info!(target: "wavcraft", "graphics adapter: {} ({})", info.name, info.backend);
}
