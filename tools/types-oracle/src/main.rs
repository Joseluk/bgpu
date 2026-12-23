//! `types-oracle` prints every table and rule of wgpu-types as lines of text. `bgpu-types-parity` prints the
//! same lines from the Blood port. `types-oracle compare FILE` requires the two to be identical.

mod env;
mod flags;
mod formats;
mod limits;
mod misc;
mod rest;
mod state;
mod textures;

use std::process::ExitCode;

/// The lines printed so far.
#[derive(Default)]
pub struct Out(pub Vec<String>);

macro_rules! line {
    ($out:expr, $($arg:tt)*) => {
        $out.0.push(format!($($arg)*))
    };
}
pub(crate) use line;

fn generate() -> Out {
    let mut out = Out::default();
    formats::print(&mut out);
    flags::print(&mut out);
    limits::print(&mut out);
    state::print(&mut out);
    textures::print(&mut out);
    rest::print(&mut out);
    misc::print(&mut out);
    env::print(&mut out);
    out
}

fn compare(expected: &[String], actual: &str) -> Result<usize, String> {
    if expected.is_empty() {
        return Err("nothing was compared".into());
    }
    let actual: Vec<&str> = actual.lines().collect();
    let differing = expected.iter().zip(&actual).filter(|(e, a)| e != a).count();
    let first = expected.iter().zip(&actual).position(|(e, a)| e != a);
    if let Some(at) = first {
        return Err(format!(
            "{differing} lines differ, the first is line {}:\n  wgpu-types: {}\n  bgpu-types: {}",
            at + 1,
            expected[at],
            actual[at]
        ));
    }
    if expected.len() != actual.len() {
        return Err(format!(
            "wgpu-types prints {} lines, bgpu-types {}",
            expected.len(),
            actual.len()
        ));
    }
    Ok(expected.len())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = generate();
    match args.as_slice() {
        [] => {
            for line in &out.0 {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        [mode, path] if mode == "compare" => {
            let result = std::fs::read_to_string(path)
                .map_err(|e| format!("{path}: {e}"))
                .and_then(|actual| compare(&out.0, &actual));
            match result {
                Ok(count) => {
                    println!("types: {count} lines compared, all identical");
                    ExitCode::SUCCESS
                }
                Err(message) => {
                    eprintln!("types: {message}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("usage: types-oracle [compare FILE]");
            ExitCode::from(2)
        }
    }
}
