//! The same as `hal-oracle`, with OpenGL: through WGL on Windows, and EGL elsewhere.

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

pub use wgpu_hal::gles as vk;

/// The extensions of OpenGL are of the context, not of the device.
fn extensions(_: &vk::Adapter, _: wgpu_types::Features) -> Vec<String> {
    Vec::new()
}

/// What the adapter keeps to itself, from its `Debug` output.
fn private(adapter: &vk::Adapter) -> Option<String> {
    let text = format!("{adapter:?}");
    let field = |name: &str, end: &str| {
        let from = &text[text.find(name).unwrap()..];
        from[..from.find(end).unwrap()].to_string()
    };
    Some(format!(
        "{} {} {} {}",
        field("private_caps: ", ", features"),
        field("workarounds: ", ", options"),
        field("shading_language_version: ", ", next_shader_id"),
        field(" es: ", ", ..").trim_start(),
    ))
}

extern "system" fn nothing() {}

/// What a draw and a bind group need.
const IDLE: [&str; 3] = [
    "glDrawArraysInstancedBaseInstance",
    "glDrawArraysInstanced",
    "glBindBufferRange",
];

#[cfg(windows)]
fn address(_: &vk::Device, name: &str) -> *const std::ffi::c_void {
    #[link(name = "opengl32")]
    extern "system" {
        fn wglGetProcAddress(name: *const std::ffi::c_char) -> *const std::ffi::c_void;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleA(name: usize) -> usize;
        fn GetProcAddress(library: usize, name: *const std::ffi::c_char)
            -> *const std::ffi::c_void;
    }
    let name = std::ffi::CString::new(name).unwrap();
    // SAFETY: a context is current, and both names end in a zero.
    unsafe {
        let found = wglGetProcAddress(name.as_ptr());
        if found.is_null() {
            GetProcAddress(
                GetModuleHandleA(c"opengl32.dll".as_ptr() as usize),
                name.as_ptr(),
            )
        } else {
            found
        }
    }
}

#[cfg(not(windows))]
fn address(device: &vk::Device, name: &str) -> *const std::ffi::c_void {
    let egl = device.context().egl_instance().unwrap();
    egl.get_proc_address(name)
        .map_or(std::ptr::null(), |f| f as *const _)
}

/// Runs `f` with a way to open devices whose draws and bindings do nothing, to time what the queue does by itself.
fn with_idle(f: impl Fn(&dyn Fn() -> setup::Session)) {
    let real = std::mem::ManuallyDrop::new(setup::Session::open());
    let _current = real.device.context().lock();
    f(&|| {
        let find = |name: &str| {
            if IDLE.contains(&name) {
                nothing as *const std::ffi::c_void
            } else {
                address(&real.device, name)
            }
        };
        // SAFETY: the context of `real` is current on this thread until `f` returns.
        let exposed = unsafe { vk::Adapter::new_external(find, Default::default()) }.unwrap();
        setup::Session::over(None, exposed)
    });
}

fn main() {
    commands::run();
}
