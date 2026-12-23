//! The same as `hal-oracle`, with Direct3D 12.

#[cfg(windows)]
mod adapters;
#[cfg(windows)]
mod commands;
#[cfg(windows)]
mod draw;
#[cfg(windows)]
mod extras;
#[cfg(windows)]
mod formats;
#[cfg(windows)]
mod halmark;
#[cfg(windows)]
mod rays;
#[cfg(windows)]
mod setup;
#[cfg(windows)]
mod surface;

#[cfg(windows)]
pub use wgpu_hal::dx12 as vk;

/// Direct3D has no extensions.
#[cfg(windows)]
fn extensions(_: &vk::Adapter, _: wgpu_types::Features) -> Vec<String> {
    Vec::new()
}

/// This back end's adapters have no `Debug`.
#[cfg(windows)]
fn private(_: &vk::Adapter) -> Option<String> {
    None
}

/// Only OpenGL can be told to do nothing.
#[cfg(windows)]
fn with_idle(_: impl Fn(&dyn Fn() -> setup::Session)) {}

fn main() {
    #[cfg(windows)]
    commands::run();
}
