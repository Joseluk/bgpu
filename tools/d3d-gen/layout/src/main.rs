//! What Rust makes of the `windows` crate: `S NAME SIZE ALIGN OFFSET...` for each struct, `C NAME VALUE` for each constant,
//! `I NAME IID` for each interface, and `T NAME FUNCTIONS METHOD=PLACE...` for its table. `gen.py` writes the list this
//! includes.

#![allow(deprecated, clippy::unnecessary_cast)]

use std::mem::{align_of, offset_of, size_of};
use windows::core::Interface;

macro_rules! layout {
    ($name:ident $ty:path, $($field:ident)*) => {
        print!("S {} {} {}", stringify!($name), size_of::<$ty>(), align_of::<$ty>());
        $(print!(" {}", offset_of!($ty, $field));)*
        println!();
    };
}
macro_rules! number {
    ($name:ident $value:path) => {
        println!("C {} {}", stringify!($name), $value)
    };
}
macro_rules! newtype {
    ($name:ident $value:path) => {
        println!("C {} {}", stringify!($name), $value.0)
    };
}
macro_rules! pointer {
    ($name:ident $value:path) => {
        println!("C {} {}", stringify!($name), $value.0 as usize)
    };
}
macro_rules! float {
    ($name:ident $value:path) => {
        println!("C {} {:08x}", stringify!($name), $value.to_bits())
    };
}
macro_rules! guid {
    ($name:ident $value:path) => {
        println!("C {} {:032x}", stringify!($name), $value.to_u128())
    };
}
macro_rules! string {
    ($name:ident $value:path) => {
        println!(
            "C {} {}",
            stringify!($name),
            unsafe { $value.to_string() }.unwrap()
        )
    };
}
macro_rules! iid {
    ($name:ident $ty:path) => {
        println!("I {} {:032x}", stringify!($name), <$ty>::IID.to_u128())
    };
}
macro_rules! table {
    ($name:ident $ty:path, $($method:ident)*) => {
        print!("T {} {}", stringify!($name), size_of::<$ty>() / 8);
        $(print!(" {}={}", stringify!($method), offset_of!($ty, $method) / 8);)*
        println!();
    };
}

include!(env!("BGPU_D3D12_ITEMS"));

fn main() {
    items();
}
