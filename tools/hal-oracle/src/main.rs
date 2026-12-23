//! Prints what wgpu-hal says and does, for `bgpu-hal-examples` to be compared with.
//!
//! - `adapters`: all that each Vulkan adapter reports.
//! - `triangle FILE`, `scene FILE`, `halmark FILE`, `rays FILE`, `mesh FILE`, `external FILE`, `layers FILE`: the pixels
//!   they draw.
//! - `surface`: what a window's surfaces report, on Windows.
//! - `record`: how long 100,000 draws take to record.

mod adapters;
mod draw;
mod extras;
mod formats;
mod halmark;
mod rays;
mod setup;
#[cfg(windows)]
mod surface;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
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
        ["surface"] => surface::print(),
        ["record"] => {
            let plain = halmark::record(100_000, 200, false);
            let bound = halmark::record(100_000, 200, true);
            println!(
                "record: {plain} us for 100000 draws, {bound} us with a bind group before each"
            );
        }
        _ => {
            eprintln!("usage: hal-oracle adapters | surface | record | (triangle | scene | halmark | rays | mesh | external | layers) FILE");
            std::process::exit(2);
        }
    }
}
