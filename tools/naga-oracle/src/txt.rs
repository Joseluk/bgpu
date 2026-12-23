//! `naga-oracle txt-cases DIR COUNT`: writes to DIR COUNT shaders whose functions sample many textures
//! through calls, so that the sets of what they sample are large and have an order to get wrong.
//!
//! `naga-oracle txt SHADERS WRITTEN`: requires what `bnaga-parity txt` wrote for each `.wgsl`,
//! WRITTEN/NAME.wgsl.txt, to be what naga's command line writes into a `.txt`.

use naga::valid::{Capabilities, ValidationFlags, Validator};
use std::{fmt::Write as _, fs, path::Path, process::ExitCode};

/// xorshift64*.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % n
    }

    /// One of `params`, or one of the `globals` called `prefix`.
    fn pick(&mut self, params: &[&str], prefix: char, globals: usize) -> String {
        let at = self.below(params.len() * 2);
        match params.get(at) {
            Some(name) => (*name).into(),
            None => format!("{prefix}{}", self.below(globals)),
        }
    }
}

fn shader(rng: &mut Rng) -> String {
    let (textures, samplers) = (2 + rng.below(13), 1 + rng.below(5));
    let mut out = String::new();
    for i in 0..textures {
        writeln!(out, "@group(0) @binding({i}) var t{i}: texture_2d<f32>;").unwrap();
    }
    for i in 0..samplers {
        writeln!(out, "@group(1) @binding({i}) var s{i}: sampler;").unwrap();
    }
    let functions = 1 + rng.below(4);
    for f in 0..functions {
        writeln!(out, "fn f{f}(pt: texture_2d<f32>, pu: texture_2d<f32>, ps: sampler) -> vec4<f32> {{\n    var v = vec4(0.0);").unwrap();
        for _ in 0..1 + rng.below(12) {
            let (t, s) = (rng.pick(&["pt", "pu"], 't', textures), rng.pick(&["ps"], 's', samplers));
            writeln!(out, "    v += textureSample({t}, {s}, vec2(0.0));").unwrap();
        }
        for callee in 0..f {
            for _ in 0..rng.below(3) {
                let t = rng.pick(&["pt", "pu"], 't', textures);
                let u = rng.below(textures);
                let s = rng.pick(&["ps"], 's', samplers);
                writeln!(out, "    v += f{callee}({t}, t{u}, {s});").unwrap();
            }
        }
        out.push_str("    return v;\n}\n");
    }
    out.push_str("@fragment fn main() -> @location(0) vec4<f32> {\n    var v = vec4(0.0);\n");
    for f in 0..functions {
        for _ in 0..1 + rng.below(3) {
            let (t, u, s) = (rng.below(textures), rng.below(textures), rng.below(samplers));
            writeln!(out, "    v += f{f}(t{t}, t{u}, s{s});").unwrap();
        }
    }
    out.push_str("    return v;\n}\n");
    out
}

pub fn cases(dir: &Path, count: usize) -> ExitCode {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    fs::create_dir_all(dir).expect("the directory");
    for i in 0..count {
        fs::write(dir.join(format!("sets-{i}.wgsl")), shader(&mut rng)).expect("a case");
    }
    println!("{count} shaders written");
    ExitCode::from(u8::from(count == 0))
}

pub fn compare(shaders: &Path, written: &Path) -> ExitCode {
    let (mut same, mut bad, mut invalid) = (0, 0, 0);
    for name in crate::shaders(shaders) {
        let Ok(module) = crate::parse(&shaders.join(&name)) else { continue };
        let info = Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&module).ok();
        let mut theirs = format!("{module:#?}\n");
        match info {
            Some(info) => write!(theirs, "\n{info:#?}\n").unwrap(),
            None => invalid += 1,
        }
        let ours = fs::read_to_string(written.join(format!("{name}.txt")));
        match ours {
            Ok(b) if theirs == b => same += 1,
            b => {
                bad += 1;
                let line = b.ok().and_then(|b| theirs.lines().zip(b.lines()).position(|(x, y)| x != y));
                println!("{name}.txt: differs at line {line:?}");
            }
        }
    }
    println!("{same} identical, {bad} different ({invalid} of the modules are not valid)");
    ExitCode::from(u8::from(bad > 0 || same == 0))
}
