//! Prints constants, layouts and the types of messages, one a line, for `gen.py check`.

use objc2::ffi;
use objc2::runtime::{AnyClass, AnyProtocol, Bool, Sel};
use std::ffi::{CStr, CString};
#[allow(unused_imports)]
use {
    objc2_app_kit as app_kit, objc2_core_foundation as core_foundation,
    objc2_foundation as foundation, objc2_metal as metal, objc2_quartz_core as quartz_core,
};

macro_rules! number {
    ($name:literal, $value:expr) => {
        println!("constant {} {}", $name, $value.0 as i128)
    };
}

macro_rules! layout {
    ($name:literal, $ty:ty, $($field:ident),*) => {
        println!("layout {} {} {}{}", $name, size_of::<$ty>(), align_of::<$ty>(), [$(std::mem::offset_of!($ty, $field)),*].map(|o| format!(" {o}")).concat())
    };
}

/// The types of a message as the runtime has them: of the protocol, or of the class.
fn message(owner: &str, is_class: bool, selector: &str) {
    let name = CString::new(owner).unwrap();
    let sel = Sel::register(&CString::new(selector).unwrap());
    let mut types = None;
    let mut from = "nothing";
    if let Some(protocol) = AnyProtocol::get(&name) {
        from = "protocol";
        for required in [true, false] {
            let d = unsafe {
                ffi::protocol_getMethodDescription(
                    protocol,
                    sel,
                    Bool::new(required),
                    Bool::new(!is_class),
                )
            };
            if !d.types.is_null() {
                types = Some(
                    unsafe { CStr::from_ptr(d.types) }
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    // Many classes only declare their messages: what `new` makes is of another one that has them.
    let made = if owner == "NSString" {
        "NSPlaceholderString".into()
    } else {
        format!("{owner}Internal")
    };
    for class_name in [owner.to_string(), made] {
        let class = AnyClass::get(&CString::new(class_name).unwrap());
        if let (None, Some(class)) = (&types, class) {
            let method = if is_class {
                class.class_method(sel)
            } else {
                class.instance_method(sel)
            };
            if let Some(method) = method {
                from = "class";
                let raw = unsafe { ffi::method_getTypeEncoding(method) };
                types = Some(
                    unsafe { CStr::from_ptr(raw) }
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    println!(
        "message {owner} {}{selector} {from} {}",
        if is_class { "+" } else { "-" },
        types.as_deref().unwrap_or("?")
    );
}

include!(env!("BGPU_METAL_ITEMS"));

fn main() {
    // Links the frameworks, so that the runtime knows their classes.
    let _ = metal::MTLCreateSystemDefaultDevice();
    let _ = (
        <quartz_core::CAMetalLayer as objc2::ClassType>::class(),
        <app_kit::NSWindow as objc2::ClassType>::class(),
    );
    items();
}
