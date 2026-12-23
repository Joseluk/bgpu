//! The same as `hal-oracle`, with Metal.

#[cfg(target_os = "macos")]
mod adapters;
#[cfg(target_os = "macos")]
mod commands;
#[cfg(target_os = "macos")]
mod draw;
#[cfg(target_os = "macos")]
mod extras;
#[cfg(target_os = "macos")]
mod formats;
#[cfg(target_os = "macos")]
mod halmark;
#[cfg(target_os = "macos")]
mod rays;
#[cfg(target_os = "macos")]
mod setup;

#[cfg(target_os = "macos")]
pub use wgpu_hal::metal as vk;

/// Metal has no extensions.
#[cfg(target_os = "macos")]
fn extensions(_: &vk::Adapter, _: wgpu_types::Features) -> Vec<String> {
    Vec::new()
}

/// This back end's adapters have no `Debug`.
#[cfg(target_os = "macos")]
fn private(_: &vk::Adapter) -> Option<String> {
    None
}

/// Only OpenGL can be told to do nothing.
#[cfg(target_os = "macos")]
fn with_idle(_: impl Fn(&dyn Fn() -> setup::Session)) {}

fn main() {
    #[cfg(target_os = "macos")]
    commands::run();
}
