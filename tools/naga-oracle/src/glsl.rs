//! GLSL. `naga-oracle glsl-options SHADERS DIR` writes, to DIR/NAME.json, sets of options to try on
//! each shader; `bnaga-parity glsl` writes what bnaga makes of each entry point with each set to
//! DIR/NAME.out; and `naga-oracle glsl SHADERS DIR` requires it to be what naga makes: the same text,
//! the same reflection info and the same errors. Where naga panics, bnaga must fail too.
//!
//! `naga-oracle glsl-variants SHADERS DIR` does the same with the altered modules, DIR/NAME.K.ir, that
//! `bnaga-parity glsl-variants` makes of each shader, and one in `VARIANT_STEP` sets.
//!
//! naga keeps reflection info in hash maps, so its lines are sorted here. The text has a fixed order.

use crate::{constants, options, pack, parse};
use naga::back::glsl::{self, Options, PipelineOptions, ReflectionInfo, Version, WriterFlags};
use naga::back::{pipeline_constants::process_overrides, PipelineConstants};
use naga::proc::{BoundsCheckPolicies, BoundsCheckPolicy as Policy};
use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};
use naga::Module;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{collections::BTreeMap, fs, num::NonZeroU32, panic, path::Path, process::ExitCode, thread};

const POLICIES: [Policy; 3] = [Policy::Unchecked, Policy::Restrict, Policy::ReadZeroSkipWrite];
const VERSIONS: [Version; 18] = [
    Version::Embedded { version: 300, is_webgl: false },
    Version::Embedded { version: 300, is_webgl: true },
    Version::Embedded { version: 310, is_webgl: false },
    Version::Embedded { version: 310, is_webgl: true },
    Version::Embedded { version: 320, is_webgl: false },
    Version::Desktop(140),
    Version::Desktop(150),
    Version::Desktop(330),
    Version::Desktop(400),
    Version::Desktop(410),
    Version::Desktop(420),
    Version::Desktop(430),
    Version::Desktop(440),
    Version::Desktop(450),
    Version::Desktop(460),
    // These are not supported.
    Version::Desktop(130),
    Version::Desktop(445),
    Version::Embedded { version: 100, is_webgl: true },
];

struct Set {
    options: Options,
    policies: BoundsCheckPolicies,
    multiview: Option<NonZeroU32>,
    /// Entry points the test leaves out.
    excluded: Vec<String>,
    /// Asks for an entry point that is not there.
    wrong_name: bool,
}

fn load(shaders: &Path, name: &str) -> Option<(Module, ModuleInfo, naga_test::Parameters, PipelineConstants)> {
    let test = options::read(shaders, name);
    let mut module = parse(&shaders.join(name)).ok()?;
    let info = options::prepare(&mut module).ok()?;
    let given = if test.pipeline_constants.is_empty() { constants(&module, false) } else { test.pipeline_constants.clone() };
    let (module, info) = process_overrides(&module, &info, None, &given).ok()?;
    let (module, info) = (module.into_owned(), info.into_owned());
    Some((module, info, test, given))
}

/// The options of naga's test first, then every version with every flag and policy.
fn sets(module: &Module, test: &naga_test::Parameters) -> Vec<Set> {
    let mut out = vec![Set {
        options: test.glsl.clone(),
        policies: test.bounds_check_policies,
        multiview: test.glsl_multiview,
        excluded: test.glsl_exclude_list.iter().cloned().collect(),
        wrong_name: false,
    }];
    let mut every_binding = glsl::BindingMap::new();
    for (i, (_, v)) in module.global_variables.iter().enumerate() {
        if let Some(b) = v.binding {
            every_binding.insert(b, i as u8 + 3);
        }
    }
    let every_other: glsl::BindingMap = every_binding.iter().step_by(2).map(|(k, v)| (*k, *v)).collect();
    let flags: Vec<WriterFlags> =
        [WriterFlags::empty()].into_iter().chain(WriterFlags::all().iter()).chain([WriterFlags::all()]).collect();
    for version in VERSIONS {
        for &writer_flags in &flags {
            for policy in POLICIES {
                // What is left goes by turns.
                let n = out.len();
                out.push(Set {
                    options: Options {
                        version,
                        writer_flags,
                        binding_map: [&every_binding, &every_other, &test.glsl.binding_map, &glsl::BindingMap::new()][n % 4].clone(),
                        zero_initialize_workgroup_memory: n % 5 != 0,
                    },
                    policies: BoundsCheckPolicies { index: policy, buffer: policy, image_load: policy, binding_array: policy },
                    multiview: if n % 7 == 3 { NonZeroU32::new(2 + n as u32 % 3) } else { None },
                    excluded: vec![],
                    wrong_name: n % 101 == 0,
                });
            }
        }
    }
    out
}

pub fn write_options(shaders: &Path, dir: &Path) -> ExitCode {
    fs::create_dir_all(dir).expect("writable directory");
    for name in options::tests(shaders, &["wgsl"]) {
        let Some((module, _, test, given)) = load(shaders, &name) else { continue };
        let policy = |p: Policy| POLICIES.iter().position(|x| *x == p).unwrap();
        let sets: Vec<Value> = sets(&module, &test)
            .iter()
            .map(|s| {
                let (version, webgl) = match s.options.version {
                    Version::Desktop(v) => (v, false),
                    Version::Embedded { version, is_webgl } => (version, is_webgl),
                };
                let p = s.policies;
                json!({
                    "version": version,
                    "es": s.options.version.is_es(),
                    "webgl": webgl,
                    "flags": s.options.writer_flags.bits(),
                    "bindings": s.options.binding_map.iter().map(|(b, to)| json!([b.group, b.binding, to])).collect::<Vec<_>>(),
                    "zero": s.options.zero_initialize_workgroup_memory,
                    "checks": [policy(p.index), policy(p.buffer), policy(p.image_load), policy(p.binding_array)],
                    "multiview": s.multiview,
                    "excluded": s.excluded,
                    "wrong_name": s.wrong_name,
                })
            })
            .collect();
        // JSON has no NaN, so `null` stands for it.
        let given: Vec<Value> = given.iter().map(|(k, v)| json!({ "key": k, "value": v })).collect();
        fs::write(dir.join(format!("{name}.json")), json!({ "constants": given, "sets": sets }).to_string()).expect("writable file");
    }
    ExitCode::SUCCESS
}

fn info_text(info: &ReflectionInfo) -> String {
    let mut lines: Vec<String> = Vec::new();
    for (name, t) in &info.texture_mapping {
        let sampler = t.sampler.map_or("none".into(), |s| s.index().to_string());
        lines.push(format!("texture {name} {} {sampler}", t.texture.index()));
    }
    lines.extend(info.uniforms.iter().map(|(g, name)| format!("uniform {} {name}", g.index())));
    lines.extend(info.varying.iter().map(|(name, l)| format!("varying {name} {} {}", l.location, l.index)));
    lines.sort();
    for i in &info.immediates_items {
        let ty = format!("{:?}", i.ty).replace("GlslScalar", "Scalar");
        lines.push(format!("immediate {} {} {} {ty}", i.access_path, i.offset, i.size_bytes));
    }
    lines.push(format!("clip distances {}", info.clip_distance_count));
    lines.join("\n")
}

#[derive(serde::Deserialize)]
struct Made {
    /// Texts, reflection info and errors, each once.
    texts: Vec<String>,
    /// For each set and entry point: 1 if it worked, then two indices into `texts`.
    results: Vec<[usize; 3]>,
}

#[derive(Default)]
struct Tally {
    own: usize,
    same: usize,
    errors: BTreeMap<String, usize>,
    different: usize,
    panics: usize,
}

impl Tally {
    fn add(&mut self, other: Tally) {
        self.own += other.own;
        self.same += other.same;
        self.different += other.different;
        self.panics += other.panics;
        for (kind, n) in other.errors {
            *self.errors.entry(kind).or_default() += n;
        }
    }
}

const THREADS: usize = 4;

/// How many altered modules `bnaga-parity` makes of each shader at most, and which sets it tries.
const VARIANTS: usize = 8;
const VARIANT_STEP: usize = 7;

pub fn compare(shaders: &Path, dir: &Path, variants: bool) -> ExitCode {
    // Its panics are counted, not shown.
    panic::set_hook(Box::new(|_| {}));
    let names = options::tests(shaders, &["wgsl"]);
    let next = AtomicUsize::new(0);
    let work = || {
        let mut tally = Tally::default();
        while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
            let Some((module, info, test, _)) = load(shaders, name) else { continue };
            let sets = sets(&module, &test);
            if !variants {
                compare_one(&module, &info, &sets, 1, &dir.join(name), &mut tally);
                continue;
            }
            for k in 0..VARIANTS {
                // Those that are not valid once altered are not written.
                let base = dir.join(format!("{name}.{k}"));
                let Ok(ir) = fs::read(format!("{}.ir", base.display())) else { continue };
                let module: Module = pack::unpack(&ir).expect("a module that bnaga packed");
                match Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&module) {
                    Ok(info) => compare_one(&module, &info, &sets, VARIANT_STEP, &base, &mut tally),
                    Err(e) => {
                        tally.different += 1;
                        println!("{name}.{k}: only naga refuses it: {:?}", e.as_inner());
                    }
                }
            }
        }
        tally
    };
    let mut tally = Tally::default();
    thread::scope(|s| {
        for t in [(); THREADS].map(|()| s.spawn(work)) {
            tally.add(t.join().expect("the comparison itself does not panic"));
        }
    });
    println!(
        "{} identical with the options of naga's tests and {} with others, {} the same error {:?}, {} where naga panics, {} different",
        tally.own,
        tally.same,
        tally.errors.values().sum::<usize>(),
        tally.errors,
        tally.panics,
        tally.different
    );
    ExitCode::from(u8::from(tally.different > 0 || tally.own == 0 || tally.same == 0))
}

/// Compares what `base` with `.out` added has for one in `step` of `sets`.
fn compare_one(module: &Module, info: &ModuleInfo, sets: &[Set], step: usize, base: &Path, tally: &mut Tally) {
    let name = base.file_name().unwrap().to_string_lossy();
    let made: Made = match fs::read(format!("{}.out", base.display())) {
        Ok(b) => serde_json::from_slice(&b).expect("what bnaga-parity writes"),
        Err(_) => {
            tally.different += 1;
            println!("{name}: bnaga wrote nothing");
            return;
        }
    };
    let mut results = made.results.iter();
    for (n, s) in sets.iter().enumerate().step_by(step) {
        for e in module.entry_points.iter().filter(|e| !s.excluded.contains(&e.name)) {
            let Some(&[ok, a, b]) = results.next() else {
                tally.different += 1;
                println!("{name}: bnaga stopped at set {n}");
                break;
            };
            let ok = ok == 1;
            let entry_point = if s.wrong_name { format!("{}?", e.name) } else { e.name.clone() };
            let pipeline = PipelineOptions { shader_stage: e.stage, entry_point, multiview: s.multiview };
            let mut text = String::new();
            let theirs = panic::catch_unwind(panic::AssertUnwindSafe(|| {
                glsl::Writer::new(&mut text, &s.options, &pipeline, s.policies).write(module, info).map(|r| info_text(&r))
            }));
            let problem = match theirs {
                Err(_) if ok => Some("naga panics, and bnaga does not fail".into()),
                Err(_) => {
                    tally.panics += 1;
                    continue;
                }
                Ok(Err(x)) if !ok && made.texts[a] == x.to_string() => {
                    let kind = format!("{x:?}");
                    *tally.errors.entry(kind.split(['(', ' ']).next().unwrap().into()).or_default() += 1;
                    continue;
                }
                Ok(Err(x)) => Some(format!("naga fails with `{x}`, bnaga {}", if ok { "does not" } else { &made.texts[a] })),
                Ok(Ok(_)) if !ok => Some(format!("only bnaga fails: {}", made.texts[a])),
                Ok(Ok(r)) => first_difference(&text, &made.texts[a]).or_else(|| first_difference(&r, &made.texts[b])),
            };
            match problem {
                None if n == 0 => tally.own += 1,
                None => tally.same += 1,
                Some(p) => {
                    tally.different += 1;
                    println!("{name}, {}, set {n} ({}, {:?}): {p}", e.name, s.options.version, s.options.writer_flags);
                }
            }
        }
    }
    if results.next().is_some() {
        tally.different += 1;
        println!("{name}: bnaga wrote more than it was asked for");
    }
}

fn first_difference(a: &str, b: &str) -> Option<String> {
    if a == b {
        return None;
    }
    let (mut x, mut y) = (a.lines(), b.lines());
    for line in 1.. {
        match (x.next(), y.next()) {
            (None, None) => break,
            (p, q) if p != q => return Some(format!("line {line}: `{}` against `{}`", p.unwrap_or("the end"), q.unwrap_or("the end"))),
            _ => {}
        }
    }
    Some("the line ends differ".into())
}
