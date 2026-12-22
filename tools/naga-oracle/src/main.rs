//! `naga-oracle ir ORIGINALS REBUILT`: parses every `.wgsl` in ORIGINALS and its namesake in
//! REBUILT with naga, and requires both to give the same IR, byte for byte.
//!
//! `naga-oracle errors DIR`: prints naga's verdict on every `.wgsl` in DIR, as
//! `file:line:col: error: message` or `file: ok`.

use std::{env, fs, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["ir", originals, rebuilt] => ir(Path::new(originals), Path::new(rebuilt)),
        ["errors", dir] => errors(Path::new(dir)),
        _ => {
            eprintln!("usage: naga-oracle ir ORIGINALS REBUILT\n       naga-oracle errors DIR");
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
    ExitCode::from(u8::from(bad > 0))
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
        .map(|(i, (x, y))| format!("IR line {}: `{}` became `{}`", i + 1, x.trim(), y.trim()))
        .unwrap_or_else(|| "the IR differs in length, or only once serialized".into())
}

fn errors(dir: &Path) -> ExitCode {
    for name in shaders(dir) {
        let src = fs::read_to_string(dir.join(&name)).unwrap();
        match naga::front::wgsl::parse_str(&src) {
            Ok(_) => println!("{name}: ok"),
            Err(e) => println!("{name}:{}", describe(&e, &src)),
        }
    }
    ExitCode::SUCCESS
}
