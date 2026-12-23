//! What `pkg/bnaga-bench` measures, with naga.

use naga::back::spv;
use naga::valid::{Capabilities, ValidationFlags, Validator};
use std::{fs, hint::black_box, panic, process::ExitCode, time::Instant};

pub fn run(rounds: usize, files: &[&str]) -> ExitCode {
    let (mut total, mut shaders, mut bytes, mut words) = ([0u64; 3], 0, 0, 0);
    // Shaders that make naga panic are left out, as those that fail are.
    panic::set_hook(Box::new(|_| {}));
    for file in files {
        let Ok(src) = fs::read_to_string(file) else { continue };
        let mut best = [u64::MAX; 3];
        let made = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            let mut size = None;
            for _ in 0..rounds {
                size = compile(&src, &mut best);
                size?;
            }
            size
        }));
        let Ok(Some(n)) = made else { continue };
        total.iter_mut().zip(best).for_each(|(t, b)| *t += b);
        shaders += 1;
        bytes += src.len();
        words += n;
    }
    let [parse, validate, write] = total.map(|t| t / 1000);
    println!("{shaders} shaders, {bytes} bytes, {words} words: parse {parse} us, validate {validate} us, SPIR-V {write} us");
    ExitCode::from(u8::from(shaders == 0))
}

/// Compiles `src` once and lowers each of `best` to what it took. Answers how many words came out.
fn compile(src: &str, best: &mut [u64; 3]) -> Option<usize> {
    let t0 = Instant::now();
    let module = naga::front::wgsl::parse_str(black_box(src)).ok()?;
    let t1 = Instant::now();
    let info = Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&module).ok()?;
    let t2 = Instant::now();
    if !module.overrides.is_empty() {
        return None;
    }
    let options = spv::Options {
        lang_version: (1, 4),
        flags: spv::WriterFlags::ADJUST_COORDINATE_SPACE | spv::WriterFlags::LABEL_VARYINGS | spv::WriterFlags::CLAMP_FRAG_DEPTH,
        ..Default::default()
    };
    let words = black_box(spv::write_vec(&module, &info, &options, None)).ok()?;
    let t3 = Instant::now();
    for (b, t) in best.iter_mut().zip([t1 - t0, t2 - t1, t3 - t2]) {
        *b = (*b).min(t.as_nanos() as u64);
    }
    Some(words.len())
}
