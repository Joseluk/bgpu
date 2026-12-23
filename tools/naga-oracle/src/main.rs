//! `naga-oracle ir ORIGINALS REBUILT`: parses every `.wgsl` in ORIGINALS and its namesake in
//! REBUILT with naga, and requires both to give the same IR, byte for byte.
//!
//! `naga-oracle modules ORIGINALS PACKED`: requires the IR bnaga packed for each `.wgsl`, in
//! PACKED/NAME.ir, to be the IR naga builds.
//!
//! `naga-oracle info ORIGINALS PACKED`: requires what bnaga found out while validating each `.wgsl`,
//! in PACKED/NAME.info, to be what naga does.
//!
//! `naga-oracle specialized ORIGINALS PACKED`: requires what bnaga made of each entry point, with its
//! overrides set as `bnaga-parity` says, to be what naga does.
//!
//! `naga-oracle cases WGSL_ERRORS_RS DIR`: writes each shader in naga's `wgsl_errors.rs` to a file
//! in DIR.
//!
//! `naga-oracle spv SHADERS WRITTEN`: requires the SPIR-V bnaga wrote for each `.wgsl`, in WRITTEN, to
//! be naga's.
//!
//! `naga-oracle glsl-cases NAGA DIR MUTANTS`: writes shaders for the GLSL front end, and `DIR/list.txt`,
//! which `bnaga-parity glsl-in DIR/out DIR/list.txt` reads; `naga-oracle glsl-in DIR/list.txt DIR/out`
//! then requires what bnaga made of each to be what naga does: see `glsl_in.rs`.
//!
//! `naga-oracle handles DIR`: see `handles.rs`.
//!
//! `naga-oracle diag-cases DIR COUNT` and `naga-oracle diag DIR WRITTEN`: see `diag.rs`.
//!
//! `naga-oracle docs-cases NAGA DIR COUNT` and `naga-oracle docs DIR WRITTEN`: see `docs.rs`.
//!
//! `naga-oracle dot SHADERS WRITTEN`: see `dot.rs`.
//!
//! `naga-oracle bin SHADERS WRITTEN`: see `bin.rs`.
//!
//! `naga-oracle txt-cases DIR COUNT` and `naga-oracle txt SHADERS WRITTEN`: see `txt.rs`.
//!
//! `naga-oracle wgsl-out SHADERS WRITTEN`: requires the WGSL bnaga wrote for each `.wgsl`, in WRITTEN,
//! to be naga's.
//!
//! `naga-oracle glsl-options SHADERS DIR`, `naga-oracle glsl SHADERS DIR` and
//! `naga-oracle glsl-variants SHADERS DIR`: see `glsl.rs`.
//!
//! `naga-oracle bench ROUNDS FILE...`: times naga as `bnaga-bench` does bnaga.
//!
//! `naga-oracle options SHADERS DIR`: writes the options of each of naga's tests, NAME.toml, to
//! DIR/NAME.json, which `bnaga-parity` can read. A test without options gives `{}`.
//!
//! `naga-oracle hlsl SHADERS WRITTEN`: requires the HLSL `bnaga-parity hlsl` wrote, in WRITTEN/NAME.hlsl, to be
//! what naga writes for each shader.
//!
//! `naga-oracle msl-options`, `msl` and `msl-variants`: see `msl.rs`.
//!
//! `naga-oracle spv-in-cases`, `spv-in-made`, `spv-in-broken` and `spv-in`: compare how each reads SPIR-V. See
//! `spv_in.rs`.
//!
//! `naga-oracle spv-tables FILE`: writes the SPIR-V numbers that bnaga's front end needs.
//!
//! `naga-oracle errors DIR all|core REPORT`: requires REPORT, what `bnaga --bulk-validate` printed for the
//! shaders in DIR, to be naga's verdict on each, labels and notes included. `core` is for what every
//! implementation of WebGPU has.

mod bench;
mod bin;
mod diag;
mod docs;
mod dot;
mod errors;
mod hlsl;
mod msl;
mod glsl;
mod glsl_cases;
mod glsl_in;
mod handles;
mod options;
mod pack;
mod spv;
mod wgsl_out;
mod spv_asm;
mod spv_in;
mod spv_made;
mod spv_tables;
mod txt;

use naga::back::{
    pipeline_constants::{process_overrides, PipelineConstantError},
    PipelineConstants,
};
use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};
use serde_json::Value;
use std::{borrow::Cow, env, fs, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["ir", originals, rebuilt] => ir(Path::new(originals), Path::new(rebuilt)),
        ["modules", originals, packed] => modules(Path::new(originals), Path::new(packed)),
        ["info", originals, packed] => info(Path::new(originals), Path::new(packed)),
        ["specialized", originals, packed] => specialized(Path::new(originals), Path::new(packed)),
        ["glsl-cases", naga, dir, mutants] => {
            glsl_cases::write(Path::new(naga), Path::new(dir), mutants.parse().expect("a number of mutants"))
        }
        ["glsl-in", list, out] => glsl_in::compare(Path::new(list), Path::new(out)),
        ["diag-cases", dir, count] => diag::cases(Path::new(dir), count.parse().expect("a number of cases")),
        ["diag", dir, written] => diag::compare(Path::new(dir), Path::new(written)),
        ["docs-cases", naga, dir, count] => docs::cases(Path::new(naga), Path::new(dir), count.parse().expect("a number of copies")),
        ["docs", dir, written] => docs::compare(Path::new(dir), Path::new(written)),
        ["handles", dir] => handles::compare(Path::new(dir)),
        ["dot", shaders, written] => dot::compare(Path::new(shaders), Path::new(written)),
        ["bin", shaders, written] => bin::compare(Path::new(shaders), Path::new(written)),
        ["txt-cases", dir, count] => txt::cases(Path::new(dir), count.parse().expect("a number of shaders")),
        ["txt", shaders, written] => txt::compare(Path::new(shaders), Path::new(written)),
        ["spv", shaders, written] => spv::compare(Path::new(shaders), Path::new(written)),
        ["wgsl-out", shaders, written] => wgsl_out::compare(Path::new(shaders), Path::new(written)),
        ["glsl-options", shaders, dir] => glsl::write_options(Path::new(shaders), Path::new(dir)),
        ["glsl", shaders, dir] => glsl::compare(Path::new(shaders), Path::new(dir), false),
        ["glsl-variants", shaders, dir] => glsl::compare(Path::new(shaders), Path::new(dir), true),
        ["bench", rounds, ref files @ ..] => bench::run(rounds.parse().expect("a number of rounds"), files),
        ["msl-options", shaders, dir] => msl::write_options(Path::new(shaders), Path::new(dir)),
        ["msl", shaders, dir] => msl::compare(Path::new(shaders), Path::new(dir)),
        ["msl-variants", shaders, dir] => msl::compare_variants(Path::new(shaders), Path::new(dir)),
        ["options", shaders, dir] => options::convert(Path::new(shaders), Path::new(dir)),
        ["hlsl", shaders, out] => hlsl::compare(Path::new(shaders), Path::new(out)),
        ["cases", tests, dir] => errors::extract(Path::new(tests), Path::new(dir)),
        ["errors", dir, "all", report] => errors::compare(Path::new(dir), Capabilities::all(), Path::new(report)),
        ["errors", dir, "core", report] => errors::compare(Path::new(dir), Capabilities::default(), Path::new(report)),
        ["spv-tables", file] => spv_tables::write(Path::new(file)),
        ["spv-in-cases", tests, dir] => spv_in::collect(Path::new(tests), Path::new(dir)),
        ["spv-in-broken", cases, out, rounds, seed] => {
            spv_in::break_cases(Path::new(cases), Path::new(out), rounds.parse().expect("a number of rounds"), seed.parse().expect("a seed"))
        }
        ["spv-in-made", out, count, seed] => {
            spv_in::make_cases(Path::new(out), count.parse().expect("a number of modules"), seed.parse().expect("a seed"))
        }
        ["spv-in-bench", rounds, cases] => spv_in::time(rounds.parse().expect("a number of rounds"), Path::new(cases)),
        ["spv-in", cases, results] => spv_in::compare(Path::new(cases), Path::new(results)),
        _ => {
            eprintln!(
                "usage: naga-oracle ir ORIGINALS REBUILT
       naga-oracle modules|info|specialized ORIGINALS PACKED
       naga-oracle options SHADERS DIR
       naga-oracle spv|hlsl|wgsl-out SHADERS WRITTEN
       naga-oracle msl-options|msl|msl-variants SHADERS DIR
       naga-oracle glsl-options|glsl|glsl-variants SHADERS DIR
       naga-oracle cases WGSL_ERRORS_RS DIR
       naga-oracle errors DIR all|core REPORT
       naga-oracle spv-in-cases TESTS_IN DIR
       naga-oracle spv-in-made OUT COUNT SEED
       naga-oracle spv-in-broken CASES OUT ROUNDS SEED
       naga-oracle spv-in CASES RESULTS
       naga-oracle spv-tables FILE
       naga-oracle glsl-cases NAGA DIR MUTANTS
       naga-oracle glsl-in LIST OUT
       naga-oracle handles DIR
       naga-oracle diag-cases DIR COUNT
       naga-oracle diag DIR WRITTEN
       naga-oracle docs-cases NAGA DIR COUNT
       naga-oracle docs DIR WRITTEN
       naga-oracle dot SHADERS WRITTEN
       naga-oracle bin SHADERS WRITTEN
       naga-oracle txt-cases DIR COUNT
       naga-oracle txt SHADERS WRITTEN
       naga-oracle bench ROUNDS FILE...
       naga-oracle spv-in-bench ROUNDS CASES"
            );
            ExitCode::from(2)
        }
    }
}

fn shaders(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("readable directory")
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".wgsl"))
        .collect();
    names.sort();
    names
}

fn ir(originals: &Path, rebuilt: &Path) -> ExitCode {
    let (mut same, mut bad) = (0, 0);
    for name in shaders(originals) {
        let a = parse(&originals.join(&name));
        let b = parse(&rebuilt.join(&name));
        let problem = match (a, b) {
            (Ok(a), Ok(b)) if bytes(&a) == bytes(&b) => None,
            (Ok(a), Ok(b)) => Some(first_difference(&a, &b)),
            (Err(e), _) => Some(format!("naga refuses the original: {e}")),
            (_, Err(e)) => Some(format!("naga refuses the rebuilt source: {e}")),
        };
        match problem {
            None => same += 1,
            Some(p) => {
                bad += 1;
                println!("{name}: {p}");
            }
        }
    }
    println!("{same} identical, {bad} not");
    ExitCode::from(u8::from(bad > 0 || same == 0))
}

fn modules(originals: &Path, packed: &Path) -> ExitCode {
    let (mut same, mut bad, mut missing) = (0, 0, 0);
    for name in shaders(originals) {
        let Ok(ours) = fs::read(packed.join(format!("{name}.ir"))) else {
            missing += 1;
            continue;
        };
        let problem = match (parse(&originals.join(&name)), pack::unpack::<naga::Module>(&ours)) {
            (Ok(theirs), Ok(ours)) => (bytes(&theirs) != bytes(&ours)).then(|| first_difference(&theirs, &ours)),
            (Err(e), _) => Some(format!("naga refuses it: {e}")),
            (_, Err(e)) => Some(format!("unreadable: {e}")),
        };
        match problem {
            None => same += 1,
            Some(p) => {
                bad += 1;
                println!("{name}: {p}");
            }
        }
    }
    println!("{same} identical, {bad} different, {missing} missing");
    ExitCode::from(u8::from(bad + missing > 0 || same == 0))
}

fn info(originals: &Path, packed: &Path) -> ExitCode {
    let (mut same, mut bad) = (0, 0);
    for name in shaders(originals) {
        let Ok(module) = parse(&originals.join(&name)) else { continue };
        let theirs = Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&module);
        let ours = fs::read(packed.join(format!("{name}.info"))).ok().map(|b| pack::unpack::<ModuleInfo>(&b));
        let problem = match (theirs, ours) {
            (Ok(a), Some(Ok(b))) => {
                let (a, b) = (sorted(serde_json::to_value(&a).unwrap()), sorted(serde_json::to_value(&b).unwrap()));
                difference("", &a, &b)
            }
            (Ok(_), None) => Some("bnaga refuses it".into()),
            (Err(_), None) => None,
            (Err(e), Some(_)) => Some(format!("only naga refuses it: {}", e.as_inner())),
            (_, Some(Err(e))) => Some(format!("unreadable: {e}")),
        };
        match problem {
            None => same += 1,
            Some(p) => {
                bad += 1;
                println!("{name}: {p}");
            }
        }
    }
    println!("{same} identical, {bad} different");
    ExitCode::from(u8::from(bad > 0 || same == 0))
}

fn specialized(originals: &Path, packed: &Path) -> ExitCode {
    let (mut same, mut bad) = (0, 0);
    for name in shaders(originals) {
        let Ok(module) = parse(&originals.join(&name)) else { continue };
        let Ok(info) = Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&module) else { continue };
        for (i, entry) in module.entry_points.iter().enumerate() {
            for all in [false, true] {
                let base = packed.join(format!("{name}.{i}.{}", if all { "all" } else { "missing" }));
                let made = process_overrides(&module, &info, Some((entry.stage, entry.name.as_str())), &constants(&module, all));
                match specialization_problem(made, &base) {
                    None => same += 1,
                    Some(p) => {
                        bad += 1;
                        println!("{}: {p}", base.file_name().unwrap().to_string_lossy());
                    }
                }
            }
        }
    }
    println!("{same} identical, {bad} different");
    ExitCode::from(u8::from(bad > 0 || same == 0))
}

fn constants(module: &naga::Module, all: bool) -> PipelineConstants {
    let missing = |o: &naga::Override| o.init.is_none();
    let key = |o: &naga::Override| o.id.map(|id| id.to_string()).or_else(|| o.name.clone());
    module
        .overrides
        .iter()
        .enumerate()
        .filter(|(_, (_, o))| all || missing(o))
        .filter_map(|(i, (_, o))| Some((key(o)?, (i + 1) as f64)))
        .collect()
}

type Specialized<'a> = Result<(Cow<'a, naga::Module>, Cow<'a, ModuleInfo>), PipelineConstantError>;

fn specialization_problem(made: Specialized, base: &Path) -> Option<String> {
    let read = |ext: &str| fs::read(format!("{}.{ext}", base.display())).ok();
    match made {
        Err(e) => {
            let ours = read("err").map(|b| String::from_utf8_lossy(&b).into_owned());
            (ours != Some(e.to_string())).then(|| format!("naga fails with `{e}`, bnaga with {ours:?}"))
        }
        Ok((Cow::Borrowed(_), _)) => (read("ir").is_some() || read("err").is_some()).then(|| "naga leaves it as it is".into()),
        Ok((module, info)) => {
            let Some(ir) = read("ir") else { return Some(format!("bnaga fails with {:?}", read("err").map(String::from_utf8))) };
            let ours: naga::Module = match pack::unpack(&ir) {
                Ok(m) => m,
                Err(e) => return Some(format!("unreadable: {e}")),
            };
            if bytes(&module) != bytes(&ours) {
                return Some(first_difference(&module, &ours));
            }
            let Ok(ours) = pack::unpack::<ModuleInfo>(&read("info")?) else { return Some("unreadable info".into()) };
            difference("", &sorted(serde_json::to_value(&*info).unwrap()), &sorted(serde_json::to_value(&ours).unwrap()))
        }
    }
}

/// `v` with its sets, which naga keeps in no order, sorted.
fn sorted(mut v: Value) -> Value {
    match &mut v {
        Value::Array(items) => items.iter_mut().for_each(|x| *x = sorted(x.take())),
        Value::Object(fields) => {
            for (key, x) in fields.iter_mut() {
                *x = sorted(x.take());
                if let ("sampling" | "sampling_set", Value::Array(items)) = (key.as_str(), x) {
                    items.sort_by_key(Value::to_string);
                }
            }
        }
        _ => {}
    }
    v
}

/// The first place where two values differ.
fn difference(at: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            x.iter().zip(y).enumerate().find_map(|(i, (x, y))| difference(&format!("{at}[{i}]"), x, y))
        }
        (Value::Object(x), Value::Object(y)) if x.keys().eq(y.keys()) => {
            x.iter().find_map(|(k, x)| difference(&format!("{at}.{k}"), x, &y[k]))
        }
        _ => (a != b).then(|| format!("{at}: {a} against {b}")),
    }
}

fn parse(path: &Path) -> Result<naga::Module, String> {
    let src = fs::read_to_string(path).map_err(|e| e.to_string())?;
    naga::front::wgsl::parse_str(&src).map_err(|e| describe(&e, &src))
}

fn describe(e: &naga::front::wgsl::ParseError, src: &str) -> String {
    match e.location(src) {
        Some(l) => format!("{}:{}: error: {}", l.line_number, l.line_position, e.message()),
        None => format!(" error: {}", e.message()),
    }
}

fn bytes(m: &naga::Module) -> Vec<u8> {
    bincode::serde::encode_to_vec(m, bincode::config::standard()).unwrap()
}

fn first_difference(a: &naga::Module, b: &naga::Module) -> String {
    let (a, b) = (format!("{a:#?}"), format!("{b:#?}"));
    a.lines()
        .zip(b.lines())
        .enumerate()
        // Spans always differ, and are not part of the comparison.
        .find(|(_, (x, y))| x != y && !x.trim().starts_with("start:") && !x.trim().starts_with("end:"))
        .map(|(i, (x, y))| format!("IR line {}: `{}` against `{}`", i + 1, x.trim(), y.trim()))
        .unwrap_or_else(|| "the IR differs in length, or only once serialized".into())
}
