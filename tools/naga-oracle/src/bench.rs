//! What `pkg/bnaga-bench` measures, with naga.

use naga::back::{glsl, hlsl, msl, spv, wgsl};
use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};
use std::{fs, hint::black_box, panic, process::ExitCode, time::Instant};

const STEPS: [&str; 7] = ["parse", "validate", "SPIR-V", "Metal", "HLSL", "GLSL", "WGSL"];

#[derive(Clone, Copy, Default)]
struct Tally {
    nanoseconds: u64,
    shaders: usize,
    size: usize,
}

impl Tally {
    fn add(&mut self, best: u64, size: usize) {
        self.nanoseconds += best;
        self.shaders += 1;
        self.size += size;
    }
}

pub fn run(rounds: usize, files: &[&str]) -> ExitCode {
    let mut totals = [Tally::default(); 7];
    // What makes naga panic is left out, as what fails is.
    panic::set_hook(Box::new(|_| {}));
    for file in files {
        if let Ok(src) = fs::read_to_string(file) {
            compile(&src, rounds, &mut totals);
        }
    }
    for (step, t) in STEPS.iter().zip(totals) {
        println!("{step}: {} us, {} shaders, {} out", t.nanoseconds / 1000, t.shaders, t.size);
    }
    ExitCode::from(u8::from(totals[0].shaders == 0))
}

/// The fastest of `rounds`, and what the last one gave.
fn time<T>(rounds: usize, mut step: impl FnMut() -> Option<T>) -> Option<(u64, T)> {
    let mut best = u64::MAX;
    let mut made = None;
    for _ in 0..rounds {
        let start = Instant::now();
        let result = black_box(step());
        best = best.min(start.elapsed().as_nanos() as u64);
        made = Some(result?);
    }
    Some((best, made?))
}

fn compile(src: &str, rounds: usize, totals: &mut [Tally; 7]) {
    let Some((parsing, module)) = time(rounds, || naga::front::wgsl::parse_str(black_box(src)).ok()) else { return };
    let validate = || Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&module).ok();
    let Some((validating, info)) = time(rounds, validate) else { return };
    if !module.overrides.is_empty() {
        return;
    }
    totals[0].add(parsing, src.len());
    totals[1].add(validating, 0);
    for (k, total) in totals.iter_mut().enumerate().skip(2) {
        let made = panic::catch_unwind(panic::AssertUnwindSafe(|| time(rounds, || write(&module, &info, k))));
        if let Ok(Some((best, size))) = made {
            total.add(best, size);
        }
    }
}

/// Writes `m` in language `step`, and answers how many bytes came out, or `None` if it cannot be.
fn write(m: &naga::Module, info: &ModuleInfo, step: usize) -> Option<usize> {
    match step {
        2 => {
            let options = spv::Options {
                lang_version: (1, 4),
                flags: spv::WriterFlags::ADJUST_COORDINATE_SPACE | spv::WriterFlags::LABEL_VARYINGS | spv::WriterFlags::CLAMP_FRAG_DEPTH,
                ..Default::default()
            };
            Some(spv::write_vec(m, info, &options, None).ok()?.len() * 4)
        }
        3 => {
            let options = msl::Options { lang_version: (3, 1), ..Default::default() };
            Some(msl::write_string(m, info, &options, &Default::default()).ok()?.0.len())
        }
        4 => {
            let options = hlsl::Options { shader_model: hlsl::ShaderModel::V6_5, ..Default::default() };
            let mut text = String::new();
            hlsl::Writer::new(&mut text, &options, &Default::default()).write(m, info, None).ok()?;
            Some(text.len())
        }
        5 => {
            // One text for each entry point.
            let options = glsl::Options { version: glsl::Version::Desktop(460), ..Default::default() };
            let mut size = 0;
            for e in &m.entry_points {
                let entry = glsl::PipelineOptions { shader_stage: e.stage, entry_point: e.name.clone(), multiview: None };
                let mut text = String::new();
                glsl::Writer::new(&mut text, &options, &entry, Default::default()).write(m, info).ok()?;
                size += text.len();
            }
            (size > 0).then_some(size)
        }
        _ => Some(wgsl::write_string(m, info, wgsl::WriterFlags::empty()).ok()?.len()),
    }
}
