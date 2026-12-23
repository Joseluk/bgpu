//! Compares the WGSL that `bnaga-parity wgsl` wrote with naga's, byte for byte, or the two errors.
//!
//! naga takes its polyfills from files with `include_str!`, so a checkout that turns line ends into
//! CR LF builds a naga that writes CR LF there. The repository has LF, so CR LF is read as LF, and the
//! number of texts where that happened is reported.

use crate::{options, parse};
use naga::back::wgsl::{write_string, WriterFlags};
use naga::compact::{compact, KeepUnused};
use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};
use naga::{Binding, BuiltIn, Expression, MathFunction, Module, Statement};
use std::{fs, panic, path::Path, process::ExitCode};

const VARIANTS: [&str; 5] = ["parsed", "compacted", "inverse", "builtin", "fallthrough"];

fn use_inverse(module: &mut Module) -> bool {
    let mut changed = false;
    let functions = module.functions.iter_mut().map(|(_, f)| f);
    for function in functions.chain(module.entry_points.iter_mut().map(|e| &mut e.function)) {
        for (_, x) in function.expressions.iter_mut() {
            if let Expression::Math { ref mut fun, .. } = *x {
                if *fun == MathFunction::Transpose {
                    *fun = MathFunction::Inverse;
                    changed = true;
                }
            }
        }
    }
    changed
}

fn use_unwritable(module: &mut Module) -> bool {
    let mut changed = false;
    for entry in module.entry_points.iter_mut() {
        for argument in entry.function.arguments.iter_mut() {
            let Some(Binding::BuiltIn(ref mut built_in)) = argument.binding else { continue };
            *built_in = match *built_in {
                BuiltIn::VertexIndex => BuiltIn::BaseVertex,
                BuiltIn::InstanceIndex => BuiltIn::BaseInstance,
                BuiltIn::LocalInvocationId => BuiltIn::WorkGroupSize,
                _ => continue,
            };
            changed = true;
        }
    }
    changed
}

/// Makes every case that has a body, but the last, fall through, in every switch at any depth.
fn use_fallthrough(block: &mut naga::Block) -> bool {
    let mut changed = false;
    for statement in block.iter_mut() {
        match *statement {
            Statement::Block(ref mut b) => changed |= use_fallthrough(b),
            Statement::If { ref mut accept, ref mut reject, .. } => {
                changed |= use_fallthrough(accept);
                changed |= use_fallthrough(reject);
            }
            Statement::Loop { ref mut body, ref mut continuing, .. } => {
                changed |= use_fallthrough(body);
                changed |= use_fallthrough(continuing);
            }
            Statement::Switch { ref mut cases, .. } => {
                let count = cases.len();
                for (i, case) in cases.iter_mut().enumerate() {
                    changed |= use_fallthrough(&mut case.body);
                    if i + 1 < count && !case.body.is_empty() {
                        case.fall_through = true;
                        changed = true;
                    }
                }
            }
            _ => {}
        }
    }
    changed
}

fn mutate(module: &mut Module, variant: usize) -> bool {
    match variant {
        2 => use_inverse(module),
        3 => use_unwritable(module),
        _ => {
            let mut changed = false;
            for (_, f) in module.functions.iter_mut() {
                changed |= use_fallthrough(&mut f.body);
            }
            for e in module.entry_points.iter_mut() {
                changed |= use_fallthrough(&mut e.function.body);
            }
            changed
        }
    }
}

fn validate(module: &Module) -> Option<ModuleInfo> {
    Validator::new(ValidationFlags::all(), Capabilities::all()).validate(module).ok()
}

/// The module of a variant and what validation finds out about it, if there is one.
fn variant(path: &Path, variant: usize) -> Option<(Module, ModuleInfo)> {
    let mut module = parse(path).ok()?;
    let info = validate(&module)?;
    if variant == 0 {
        return Some((module, info));
    }
    compact(&mut module, KeepUnused::No);
    if variant > 1 && !mutate(&mut module, variant) {
        return None;
    }
    let info = validate(&module)?;
    Some((module, info))
}

#[derive(Default)]
struct Tally {
    texts: [usize; 5],
    errors: [usize; 5],
    /// naga panicked and bnaga reported an error.
    panics: [usize; 5],
    different: usize,
    crlf: usize,
}

pub fn compare(shaders: &Path, written: &Path) -> ExitCode {
    let mut tally = Tally::default();
    let names = options::tests(shaders, &["wgsl"]);
    // Its panics are counted, not shown.
    panic::set_hook(Box::new(|_| {}));
    for name in names {
        for (v, variant_name) in VARIANTS.iter().enumerate() {
            let made = panic::catch_unwind(|| variant(&shaders.join(&name), v)).ok().flatten();
            for (flags, typed) in [(WriterFlags::empty(), "plain"), (WriterFlags::EXPLICIT_TYPES, "typed")] {
                let base = written.join(format!("{name}.{variant_name}.{typed}"));
                let read = |ext: &str| fs::read_to_string(format!("{}.{ext}", base.display())).ok();
                let (text, error) = (read("wgsl"), read("err"));
                let Some((module, info)) = made.as_ref() else {
                    if text.is_some() || error.is_some() {
                        tally.report(&base, "naga has no module here, but bnaga wrote one");
                    }
                    continue;
                };
                match panic::catch_unwind(|| write_string(module, info, flags).map_err(|e| e.to_string())) {
                    Ok(Ok(theirs)) => {
                        let unix = theirs.replace("\r\n", "\n");
                        tally.crlf += usize::from(unix != theirs);
                        match text {
                            Some(ours) if ours == unix => tally.texts[v] += 1,
                            Some(ours) => tally.report(&base, &first_difference(&unix, &ours)),
                            None => tally.report(&base, &format!("bnaga wrote nothing: {error:?}")),
                        }
                    }
                    Ok(Err(theirs)) => match error {
                        Some(ours) if ours == theirs => tally.errors[v] += 1,
                        ours => tally.report(&base, &format!("naga fails with `{theirs}`, bnaga with {ours:?}")),
                    },
                    Err(_) => match (text, error) {
                        (None, Some(_)) => tally.panics[v] += 1,
                        _ => tally.report(&base, "naga panics, but bnaga does not fail"),
                    },
                }
            }
        }
    }
    let sum = |a: &[usize; 5]| a.iter().sum::<usize>();
    for (v, name) in VARIANTS.iter().enumerate() {
        println!("{name}: {} texts, {} errors, {} panics", tally.texts[v], tally.errors[v], tally.panics[v]);
    }
    println!(
        "{} texts and {} errors identical, {} where naga panics, {} different; {} texts of naga's had CR LF",
        sum(&tally.texts),
        sum(&tally.errors),
        sum(&tally.panics),
        tally.different,
        tally.crlf
    );
    ExitCode::from(u8::from(tally.different > 0 || sum(&tally.texts) == 0))
}

impl Tally {
    fn report(&mut self, base: &Path, problem: &str) {
        self.different += 1;
        println!("{}: {problem}", base.file_name().unwrap().to_string_lossy());
    }
}

fn first_difference(theirs: &str, ours: &str) -> String {
    theirs
        .split('\n')
        .zip(ours.split('\n'))
        .enumerate()
        .find(|(_, (a, b))| a != b)
        .map(|(i, (a, b))| format!("line {}: `{a}` against `{b}`", i + 1))
        .unwrap_or_else(|| "one text is longer than the other".into())
}
