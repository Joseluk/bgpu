//! What both programs do, each with its own back end.

use crate::{adapters, draw, extras, halmark, rays, setup::Session};

/// The adapter that `--adapter=N` names, or the first.
pub fn adapter() -> usize {
    std::env::args()
        .find_map(|a| a.strip_prefix("--adapter=").map(|n| n.parse().unwrap()))
        .unwrap_or(0)
}

/// `--validate` turns the validation layer on, if there is one.
pub fn flags() -> wgpu_types::InstanceFlags {
    if std::env::args().any(|a| a == "--validate") {
        wgpu_types::InstanceFlags::VALIDATION | wgpu_types::InstanceFlags::DEBUG
    } else {
        wgpu_types::InstanceFlags::empty()
    }
}

/// Writes warnings and errors to the standard error.
struct Stderr;

impl log::Log for Stderr {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        eprintln!("{} {}", record.level(), record.args());
    }
    fn flush(&self) {}
}

pub fn run() {
    log::set_logger(&Stderr).unwrap();
    log::set_max_level(log::LevelFilter::Warn);
    let args: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with("--"))
        .collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["adapters"] => adapters::print(),
        ["triangle", file] => std::fs::write(file, draw::triangle()).unwrap(),
        ["scene", file] => {
            let (pixels, passed) = draw::scene();
            std::fs::write(file, pixels).unwrap();
            println!("scene: {} and {} samples passed", passed[0], passed[1]);
        }
        ["halmark", file] => {
            let (pixels, frame) = halmark::halmark(4096, 60);
            std::fs::write(file, pixels).unwrap();
            println!("halmark: {frame} us a frame");
        }
        ["rays", file] => {
            let (pixels, sizes) = rays::rays();
            std::fs::write(file, pixels).unwrap();
            println!("rays: {sizes}");
        }
        ["mesh", file] => std::fs::write(file, extras::mesh()).unwrap(),
        ["external", file] => std::fs::write(file, extras::external()).unwrap(),
        ["layers", file] => std::fs::write(file, extras::layers()).unwrap(),
        #[cfg(windows)]
        ["surface"] => crate::surface::print(),
        ["record"] => {
            let plain = halmark::record(100_000, 200, false);
            let bound = halmark::record(100_000, 200, true);
            println!(
                "record: {plain} us for 100000 draws, {bound} us with a bind group before each"
            );
        }
        ["submit"] => {
            let plain = halmark::submit(Session::open(), 100_000, 30, false);
            let bound = halmark::submit(Session::open(), 100_000, 30, true);
            println!(
                "submit: {plain} us for 100000 draws, {bound} us with a bind group before each"
            );
            crate::with_idle(|open| {
                let plain = halmark::submit(open(), 100_000, 100, false);
                let bound = halmark::submit(open(), 100_000, 100, true);
                println!("walk: {plain} us for 100000 draws that do nothing, {bound} us with a bind group before each");
            });
        }
        _ => {
            eprintln!("usage: hal-oracle [--adapter=N] [--validate] adapters | surface | record | submit | (triangle | scene | halmark | rays | mesh | external | layers) FILE");
            std::process::exit(2);
        }
    }
}
