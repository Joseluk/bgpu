//! Prints each function and constant of `BGPU_GL_ITEMS`, as the Rust compiler sees them in the crates.

use std::ffi::{c_char, c_void};

/// What a type looks like to C.
trait Abi {
    fn name() -> String;
}

macro_rules! plain {
    ($($t:ty)*) => { $(impl Abi for $t { fn name() -> String { stringify!($t).into() } })* };
}
plain!(u8 i16 u16 i32 u32 i64 u64 f32 f64);

impl Abi for () {
    fn name() -> String {
        "()".into()
    }
}

/// `usize` and `isize` have 64 bits wherever this runs.
impl Abi for usize {
    fn name() -> String {
        "u64".into()
    }
}
impl Abi for isize {
    fn name() -> String {
        "i64".into()
    }
}

trait Pointee {
    fn name() -> String;
}

macro_rules! pointee {
    ($($t:ty)*) => { $(impl Pointee for $t { fn name() -> String { format!("ptr {}", <$t as Abi>::name()) } })* };
}
pointee!(u8 i16 u16 i32 u32 i64 u64 f32 f64 usize isize);

/// Nothing says what they point to, or it is text, or a handle.
macro_rules! opaque {
    ($($t:ty)*) => { $(impl Pointee for $t { fn name() -> String { "ptr".into() } })* };
}
opaque!(c_void gl46::__GLsync);

/// Text and signed bytes have one type in Rust.
impl Pointee for c_char {
    fn name() -> String {
        "ptr i8".into()
    }
}
impl<T> Pointee for *const T {
    fn name() -> String {
        "ptr ptr".into()
    }
}
impl<T> Pointee for *mut T {
    fn name() -> String {
        "ptr ptr".into()
    }
}
impl<T: Pointee> Abi for *const T {
    fn name() -> String {
        T::name()
    }
}
impl<T: Pointee> Abi for *mut T {
    fn name() -> String {
        T::name()
    }
}

/// The address of a function, which may be null or not.
impl<T> Abi for Option<T> {
    fn name() -> String {
        "ptr".into()
    }
}
impl Abi for extern "system" fn() {
    fn name() -> String {
        "ptr".into()
    }
}

#[cfg(windows)]
opaque!(
    glutin_wgl_sys::wgl::types::LAYERPLANEDESCRIPTOR
    glutin_wgl_sys::wgl::types::GLYPHMETRICSFLOAT
    glutin_wgl_sys::wgl::types::__PROC_fn
    windows_sys::Win32::Graphics::OpenGL::PIXELFORMATDESCRIPTOR
    windows_sys::Win32::UI::WindowsAndMessaging::WNDCLASSEXA
    windows_sys::Win32::UI::WindowsAndMessaging::MSG
    windows_sys::Win32::Security::SECURITY_ATTRIBUTES
    windows_sys::Win32::System::Threading::SRWLOCK
);

fn constant(name: &str, value: i128, ty: &str) {
    println!("{name} {} {value}", if ty == "usize" { "u64" } else { ty });
}

fn line<const N: usize>(name: &str, params: [String; N], result: String) {
    println!("{name} ({}) -> {result}", params.join(", "));
}

trait Method<S> {
    fn show(name: &str);
}
trait Function {
    fn show(name: &str);
}

macro_rules! arity {
    ($($p:ident)*) => {
        impl<S, R: Abi, $($p: Abi),*> Method<S> for unsafe fn(&S, $($p),*) -> R {
            fn show(name: &str) { line(name, [$($p::name()),*], R::name()) }
        }
        impl<R: Abi, $($p: Abi),*> Function for unsafe extern "system" fn($($p),*) -> R {
            fn show(name: &str) { line(name, [$($p::name()),*], R::name()) }
        }
    };
}
arity!();
arity!(A);
arity!(A B);
arity!(A B C);
arity!(A B C D);
arity!(A B C D E);
arity!(A B C D E F);
arity!(A B C D E F G);
arity!(A B C D E F G H);
arity!(A B C D E F G H I);
arity!(A B C D E F G H I J);
arity!(A B C D E F G H I J K);
arity!(A B C D E F G H I J K L);
arity!(A B C D E F G H I J K L M);
arity!(A B C D E F G H I J K L M N);
arity!(A B C D E F G H I J K L M N O);
arity!(A B C D E F G H I J K L M N O P);
arity!(A B C D E F G H I J K L M N O P Q);

fn method<S, F: Method<S>>(name: &str, _: F) {
    F::show(name)
}
fn function<F: Function>(name: &str, _: F) {
    F::show(name)
}

type Egl = khronos_egl::Dynamic<libloading::Library, khronos_egl::EGL1_5>;

include!(env!("BGPU_GL_ITEMS"));

fn main() {
    items();
}
