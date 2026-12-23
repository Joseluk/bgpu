//! Prints what wgpu-hal says and does with Vulkan, for `bgpu-hal-examples` to be compared with.
//!
//! - `adapters`: all that each Vulkan adapter reports.
//! - `triangle FILE`, `scene FILE`, `halmark FILE`, `rays FILE`, `mesh FILE`, `external FILE`, `layers FILE`: the pixels
//!   they draw.
//! - `surface`: what a window's surfaces report, on Windows.
//! - `record`: how long 100,000 draws take to record.

mod adapters;
mod commands;
mod draw;
mod extras;
mod formats;
mod halmark;
mod rays;
mod setup;
#[cfg(windows)]
mod surface;

pub use wgpu_hal::vulkan as vk;

/// The extensions a device is opened with.
fn extensions(adapter: &vk::Adapter, features: wgpu_types::Features) -> Vec<String> {
    adapter
        .required_device_extensions(features)
        .iter()
        .map(|e| e.to_str().unwrap().to_string())
        .collect()
}

/// The adapter as `Debug` writes it.
fn debug(adapter: &vk::Adapter) -> Option<String> {
    Some(format!("{adapter:#?}"))
}

fn main() {
    commands::run();
}
