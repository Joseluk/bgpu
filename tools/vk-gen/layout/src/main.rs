//! What Rust makes of ash's types: one line for each struct, `S NAME SIZE ALIGN OFFSET...`, and one for each constant
//! of an enum or a set of flags, `C TYPE NAME VALUE`. `gen.py` writes the list this includes.

#![allow(deprecated)]

use ash::vk;
use std::mem::{align_of, offset_of, size_of};

macro_rules! layout {
    ($name:ident $($field:ident)*) => {
        print!("S {} {} {}", stringify!($name), size_of::<vk::$name>(), align_of::<vk::$name>());
        $(print!(" {}", offset_of!(vk::$name, $field));)*
        println!();
    };
}

macro_rules! constant {
    ($name:ident $constant:ident) => {
        println!(
            "C {} {} {}",
            stringify!($name),
            stringify!($constant),
            vk::$name::$constant.as_raw()
        );
    };
}

include!(env!("BGPU_VK_ITEMS"));

fn main() {
    items();
}
