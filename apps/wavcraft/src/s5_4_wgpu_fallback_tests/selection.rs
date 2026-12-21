//! Adapter selection order, backend configuration, and retry-eligibility tests for S5.4.

use super::super::*;
use super::{adapter, adapter_error, create_new, hw, pick};
use eframe::wgpu::{Backend, DeviceType};

#[cfg(any(windows, target_os = "linux"))]
#[test]
fn the_first_attempt_keeps_gl_out_of_the_windows_instance() {
    assert!(std::env::var_os("WGPU_BACKEND").is_none(), "unset WGPU_BACKEND to run this test (it overrides the fallback on purpose)");
    let mut options = eframe::NativeOptions::default();
    configure_graphics(&mut options);
    let create = create_new(&options, "configure_graphics");
    let backends = create.instance_descriptor.backends;
    if cfg!(windows) {
        let wanted = eframe::wgpu::Backends::DX12 | eframe::wgpu::Backends::VULKAN;
        assert!(backends.contains(wanted), "the first attempt on Windows must enable {wanted:?}, got {backends:?}");
        assert!(
            !backends.contains(eframe::wgpu::Backends::GL),
            "the first attempt on Windows must not enable GL (an OpenGL instance can crash the driver before the window appears), got {backends:?}"
        );
    } else {
        let wanted = eframe::wgpu::Backends::VULKAN | eframe::wgpu::Backends::GL;
        assert!(backends.contains(wanted), "the first attempt on Linux keeps today's {wanted:?}, got {backends:?}");
    }
    assert!(
        create.native_adapter_selector.is_some(),
        "configure_graphics must set native_adapter_selector so the pick follows DX12 -> Vulkan -> GL and is logged"
    );
}

#[test]
fn the_gl_fallback_configuration_is_gl_only() {
    let mut options = eframe::NativeOptions::default();
    configure_gl_fallback(&mut options);
    let create = create_new(&options, "configure_gl_fallback");
    let backends = create.instance_descriptor.backends;
    assert_eq!(backends, eframe::wgpu::Backends::GL, "the fallback launch must enable GL and nothing else");
    assert!(create.native_adapter_selector.is_some(), "configure_gl_fallback must set native_adapter_selector so the GL pick is logged");
}

#[test]
fn dx12_is_picked_first_then_vulkan_then_gl() {
    let all = [hw("gl card", Backend::Gl), hw("vk card", Backend::Vulkan), hw("dx card", Backend::Dx12)];
    assert_eq!(pick(&all), Some(2), "with DX12, Vulkan and GL adapters the DX12 one is used");
    let no_dx12 = [hw("gl card", Backend::Gl), hw("vk card", Backend::Vulkan)];
    assert_eq!(pick(&no_dx12), Some(1), "without a DX12 adapter the Vulkan one is used");
    let gl_only = [hw("gl card", Backend::Gl)];
    assert_eq!(pick(&gl_only), Some(0), "without DX12 or Vulkan adapters the GL one is used");
    let two_vulkan = [hw("first", Backend::Vulkan), hw("second", Backend::Vulkan)];
    assert_eq!(pick(&two_vulkan), Some(0));
}

#[test]
fn a_software_adapter_is_used_only_when_no_hardware_adapter_is_left() {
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
fn only_a_graphics_error_from_the_first_attempt_retries_with_gl() {
    assert!(should_retry_with_gl(&adapter_error("no DX12, Vulkan or GL graphics adapter")), "no usable adapter must retry with GL");
    assert!(
        should_retry_with_gl(&eframe::Error::Wgpu(eframe::egui_wgpu::WgpuError::NoSurfaceFormatsAvailable)),
        "a graphics error before the window starts must retry with GL"
    );
    let app_failed = eframe::Error::AppCreation(Box::new(std::io::Error::other("settings file unreadable")));
    assert!(!should_retry_with_gl(&app_failed), "a non-graphics error must not relaunch with GL");
}
