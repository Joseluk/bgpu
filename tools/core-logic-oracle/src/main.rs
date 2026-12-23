//! Checks `bgpu-core` against wgpu-core. Each command compares what `bgpu-core-parity COMMAND` wrote with what
//! wgpu-core does, and fails if they differ or if there was nothing to compare.
//!
//! `core-logic-oracle track FILE SEED STEPS`: see `tracking.rs`.
//!
//! `core-logic-oracle rest FILE SEED STEPS`: see `rest.rs`.
//!
//! `core-logic-oracle bench ROUNDS`: see `bench.rs`.
//!
//! `core-logic-oracle internal DIR`: see `internal.rs`.
//!
//! `core-logic-oracle cases SHADERS DIR` and `core-logic-oracle validation DIR`: see `pipelines.rs`.
//!
//! `core-logic-oracle init FILE SEED STEPS`: see `initialization.rs`.

mod bench;
mod initialization;
mod internal;
mod pipelines;
mod random;
mod rest;
mod tracking;
mod wgpu_core;

use std::{env, fs, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["track", file, seed, steps] => compare(
            "track",
            file,
            &tracking::run(number(seed), number(steps) as u32),
        ),
        ["init", file, seed, steps] => compare(
            "init",
            file,
            &initialization::run(number(seed), number(steps) as u32),
        ),
        ["bench", rounds] => {
            bench::run(number(rounds) as u32);
            ExitCode::SUCCESS
        }
        ["rest", file, seed, steps] => {
            compare("rest", file, &rest::run(number(seed), number(steps) as u32))
        }
        ["cases", shaders, dir] => pipelines::write_cases(Path::new(shaders), Path::new(dir)),
        ["internal", dir] => internal::compare(Path::new(dir)),
        ["validation", dir] => pipelines::compare(Path::new(dir)),
        _ => {
            eprintln!(
                "usage: core-logic-oracle track|init|rest FILE SEED STEPS
       core-logic-oracle bench ROUNDS
       core-logic-oracle cases SHADERS DIR
       core-logic-oracle validation|internal DIR"
            );
            ExitCode::from(2)
        }
    }
}

fn number(s: &str) -> u64 {
    s.parse().expect("a number")
}

/// Requires `file` to hold `expected`, and shows the first lines that differ.
fn compare(what: &str, file: &str, expected: &str) -> ExitCode {
    let found = fs::read_to_string(file).expect("a readable file");
    let lines = expected.lines().count();
    if lines == 0 {
        println!("{what}: nothing to compare");
        return ExitCode::FAILURE;
    }
    if found == expected {
        println!("{what}: {lines} lines are the same");
        return ExitCode::SUCCESS;
    }
    let (mut a, mut b) = (expected.lines(), found.lines());
    let mut before = "";
    for at in 1.. {
        match (a.next(), b.next()) {
            (None, None) => break,
            (x, y) if x == y => {
                if x.is_some_and(|x| x.contains(": ")) {
                    before = x.unwrap();
                }
            }
            (x, y) => {
                println!(
                    "{what}: line {at} differs, after `{before}`\n  wgpu: {x:?}\n  bgpu: {y:?}"
                );
                break;
            }
        }
    }
    ExitCode::FAILURE
}
