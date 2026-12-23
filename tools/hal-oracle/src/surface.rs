//! What each kind of surface of a window reports, on Windows.

use wgpu_hal::{Adapter as _, Instance as _};
use wgpu_types as wgt;

const IS_DX12: bool = matches!(
    <crate::vk::Api as wgpu_hal::Api>::VARIANT,
    wgt::Backend::Dx12
);

#[link(name = "user32")]
extern "system" {
    fn CreateWindowExA(
        ex: u32,
        class: *const u8,
        name: *const u8,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: usize,
        menu: usize,
        instance: usize,
        param: usize,
    ) -> usize;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleA(name: usize) -> usize;
}

pub fn print() {
    let instance_handle = unsafe { GetModuleHandleA(0) };
    let class = c"STATIC".as_ptr().cast();
    let hwnd = unsafe {
        CreateWindowExA(
            0,
            class,
            class,
            0x00CF_0000,
            80,
            80,
            640,
            480,
            0,
            0,
            instance_handle,
            0,
        )
    };
    for kind in [
        wgt::VulkanSwapchainKind::Native,
        wgt::VulkanSwapchainKind::DxgiFromHwnd,
        wgt::VulkanSwapchainKind::DxgiFromVisual,
    ] {
        let mut backend_options = wgt::BackendOptions::from_env_or_default();
        backend_options.vulkan.swapchain_kind = kind;
        // Direct3D 12 always presents through DXGI.
        backend_options.dx12.presentation_system = match kind {
            wgt::VulkanSwapchainKind::Native if IS_DX12 => continue,
            wgt::VulkanSwapchainKind::DxgiFromVisual => wgt::Dx12SwapchainKind::DxgiFromVisual,
            _ => wgt::Dx12SwapchainKind::DxgiFromHwnd,
        };
        let descriptor = wgpu_hal::InstanceDescriptor {
            name: "hal-oracle",
            flags: crate::commands::flags(),
            memory_budget_thresholds: wgt::MemoryBudgetThresholds::default(),
            backend_options,
            telemetry: None,
            display: None,
        };
        let instance = unsafe { crate::vk::Instance::init(&descriptor) }.unwrap();
        let mut handle =
            raw_window_handle::Win32WindowHandle::new((hwnd as isize).try_into().unwrap());
        handle.hinstance = Some((instance_handle as isize).try_into().unwrap());
        let display = raw_window_handle::RawDisplayHandle::Windows(
            raw_window_handle::WindowsDisplayHandle::new(),
        );
        let surface = unsafe { instance.create_surface(display, handle.into()) }.unwrap();
        for (i, exposed) in unsafe { instance.enumerate_adapters(None, None) }
            .iter()
            .enumerate()
        {
            let Some(caps) = (unsafe { exposed.adapter.surface_capabilities(&surface) }) else {
                println!("{kind:?} {i} none");
                continue;
            };
            for f in &caps.formats {
                println!(
                    "{kind:?} {i} format {} {}",
                    crate::adapters::name(f.format),
                    f.color_spaces.bits()
                );
            }
            println!("{kind:?} {i} modes {:?}", caps.present_modes);
            println!("{kind:?} {i} alpha {:?}", caps.composite_alpha_modes);
            println!("{kind:?} {i} latency {:?}", caps.maximum_frame_latency);
            println!("{kind:?} {i} usage {}", caps.usage.bits());
            println!(
                "{kind:?} {i} extent {:?}",
                caps.current_extent.map(|e| (e.width, e.height))
            );
            let Some(hdr) = (unsafe { exposed.adapter.surface_display_hdr_info(&surface) }) else {
                println!("{kind:?} {i} no hdr");
                continue;
            };
            let l = hdr.luminance.unwrap();
            println!(
                "{kind:?} {i} nits {:?} {:?} {:?} {:?}",
                l.max_nits, l.max_full_frame_nits, l.min_nits, l.sdr_white_nits
            );
            let c = hdr.chromaticity.unwrap();
            println!(
                "{kind:?} {i} colors {:?} {:?} {:?} {:?}",
                c.red, c.green, c.blue, c.white
            );
            let r = hdr.coarse.unwrap();
            println!(
                "{kind:?} {i} range {:?} {:?} bits {:?}",
                r.high_dynamic_range, r.gamut, hdr.bits_per_color
            );
        }
    }
}
