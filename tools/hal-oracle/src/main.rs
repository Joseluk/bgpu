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

/// What the adapter keeps to itself, from its `Debug` output.
fn private(adapter: &vk::Adapter) -> Option<String> {
    let text = format!("{adapter:#?}");
    let start = text.find("private_caps: PrivateCapabilities {").unwrap();
    let lines: Vec<&str> = text[start..].lines().collect();
    let joined = lines[1..].join(" ");
    Some(joined.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Only OpenGL can be told to do nothing.
fn with_idle(_: impl Fn(&dyn Fn() -> setup::Session)) {}

fn main() {
    commands::run();
}
