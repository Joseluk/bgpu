//! `naga-oracle handles DIR`: validates each module `bnaga-parity handles` broke, DIR/NAME.ir, and
//! requires naga's error and its causes to be those in DIR/NAME.err.

use crate::pack;
use naga::valid::{Capabilities, ValidationFlags, Validator};
use std::{error::Error, fs, panic, path::Path, process::ExitCode};

pub fn compare(dir: &Path) -> ExitCode {
    let mut names: Vec<_> = fs::read_dir(dir)
        .expect("readable directory")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "ir"))
        .collect();
    names.sort();
    let (mut same, mut accepted, mut bad, mut unanswered, mut unrepresentable) = (0, 0, 0, 0, 0);
    let mut accepted_unanswered = 0;
    // Only the number of modules without an answer matters.
    panic::set_hook(Box::new(|_| {}));
    for path in names {
        let bytes = fs::read(&path).unwrap();
        let ours = fs::read_to_string(path.with_extension("err")).ok();
        // A broken id can make two types equal, which naga's arena of unique types cannot hold.
        let module = match pack::unpack::<naga::Module>(&bytes) {
            Ok(m) if usize::from(bytes[0]) < 128 && m.types.len() == usize::from(bytes[0]) => m,
            Ok(m) if bytes[0] >= 128 && m.types.len() == usize::from(bytes[0] & 127) + 128 * usize::from(bytes[1]) => m,
            _ => {
                unrepresentable += 1;
                continue;
            }
        };
        let theirs = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            match Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&module) {
                Ok(_) => String::new(),
                Err(e) => chain(e.as_inner()),
            }
        }));
        let Some(ours) = ours else {
            println!("{}: bnaga said nothing", path.display());
            bad += 1;
            continue;
        };
        match theirs {
            Err(_) => {
                unanswered += 1;
                accepted_unanswered += usize::from(ours.is_empty());
            }
            Ok(theirs) if theirs == ours && theirs.is_empty() => accepted += 1,
            Ok(theirs) if theirs == ours => same += 1,
            Ok(theirs) => {
                bad += 1;
                println!("{}:\n  naga:  {}\n  bnaga: {}", path.file_name().unwrap().to_string_lossy(), theirs.replace('\n', " | "), ours.replace('\n', " | "));
            }
        }
    }
    println!(
        "{same} errors identical, {accepted} accepted by both, {bad} different, {unanswered} without an answer from naga ({accepted_unanswered} of them accepted by bnaga), {unrepresentable} beyond naga's arenas"
    );
    ExitCode::from(u8::from(bad > 0 || same == 0))
}

fn chain(e: &dyn Error) -> String {
    let mut out = e.to_string();
    let mut at = e.source();
    while let Some(cause) = at {
        out += &format!("\n{cause}");
        at = cause.source();
    }
    out
}
