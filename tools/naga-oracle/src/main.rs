//! `naga-oracle ir ORIGINALS REBUILT`: parses every `.wgsl` in ORIGINALS and its namesake in
//! REBUILT with naga, and requires both to give the same IR, byte for byte.
//!
//! `naga-oracle modules ORIGINALS PACKED`: requires the IR bnaga packed for each `.wgsl`, in
//! PACKED/NAME.ir, to be the IR naga builds.
//!
//! `naga-oracle info ORIGINALS PACKED`: requires what bnaga found out while validating each `.wgsl`,
//! in PACKED/NAME.info, to be what naga does.
//!
//! `naga-oracle cases WGSL_ERRORS_RS DIR`: writes each shader in naga's `wgsl_errors.rs` to a file
//! in DIR.
//!
//! `naga-oracle errors DIR all|core REPORT`: requires REPORT, what `bnaga check` printed for the
//! shaders in DIR, to be naga's verdict on each, labels and notes included. `core` is for `--core`.

mod errors;
mod pack;

use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};
use serde_json::Value;
use std::{env, fs, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["ir", originals, rebuilt] => ir(Path::new(originals), Path::new(rebuilt)),
        ["modules", originals, packed] => modules(Path::new(originals), Path::new(packed)),
        ["info", originals, packed] => info(Path::new(originals), Path::new(packed)),
        ["cases", tests, dir] => errors::extract(Path::new(tests), Path::new(dir)),
        ["errors", dir, "all", report] => errors::compare(Path::new(dir), Capabilities::all(), Path::new(report)),
        ["errors", dir, "core", report] => errors::compare(Path::new(dir), Capabilities::default(), Path::new(report)),
        _ => {
            eprintln!("usage: naga-oracle ir ORIGINALS REBUILT\n       naga-oracle modules ORIGINALS PACKED\n       naga-oracle cases WGSL_ERRORS_RS DIR\n       naga-oracle errors DIR all|core REPORT\n       naga-oracle info ORIGINALS PACKED");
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
