//! `internal DIR`: requires the shaders wgpu uses on its own to be the same in bgpu, and every label to be there.
//! `bgpu-core-parity internal DIR` writes them.

use crate::wgpu_core::internal as wgpu;
use std::{fs, path::Path, process::ExitCode};

pub fn compare(dir: &Path) -> ExitCode {
    let read = |name: &str| fs::read_to_string(dir.join(name)).expect(name);
    // Those that are made by `format!` are indented as the Rust code around them.
    let lines = |s: &str| {
        s.trim()
            .lines()
            .map(|l| l.trim().to_owned())
            .collect::<Vec<_>>()
    };
    let timestamps = format!("{}\n{}", wgpu::COMMON, wgpu::TIMESTAMP_NORMALIZATION);
    let mut bad = 0;
    for (name, text) in [
        ("dispatch", wgpu::dispatch_shader(1234)),
        (
            "trace_rays",
            wgpu::trace_rays_shader([256 * 1234, 257 * 1234, 64 * 1234], 99),
        ),
        ("draw", wgpu::VALIDATE_DRAW.into()),
        ("timestamps", timestamps),
    ] {
        naga::front::wgsl::parse_str(&text).expect("a valid shader");
        if lines(&text) != lines(&read(&format!("{name}.wgsl"))) {
            bad += 1;
            println!("internal: {name}.wgsl is another shader");
        }
    }
    let found = read("labels.txt");
    let found: Vec<_> = found.lines().collect();
    let mut wanted: Vec<String> = Vec::new();
    for label in wgpu::DISPATCH_LABELS {
        wanted.extend(["dispatch", "trace rays"].map(|n| label.replace("{name}", n)));
    }
    wanted.extend(
        wgpu::DRAW_LABELS
            .iter()
            .chain(wgpu::TIMESTAMP_LABELS)
            .map(|l| l.to_string()),
    );
    wanted.sort();
    wanted.dedup();
    for label in wanted.iter().filter(|l| !found.contains(&l.as_str())) {
        bad += 1;
        println!("internal: there is no `{label}`");
    }
    for label in found.iter().filter(|l| !wanted.iter().any(|w| w == *l)) {
        bad += 1;
        println!("internal: wgpu has no `{label}`");
    }
    println!(
        "internal: 4 shaders and {} labels, {bad} wrong",
        wanted.len()
    );
    ExitCode::from((bad > 0) as u8)
}
