//! Metal Shading Language. `naga-oracle msl-options SHADERS DIR` writes, to DIR/NAME.json, sets of
//! options to try on each shader; `bnaga-parity msl` writes what bnaga makes of each to
//! DIR/NAME.out; and `naga-oracle msl SHADERS DIR` requires it to be what naga does: the same text,
//! the same names of entry points, and the same errors. Where naga panics, bnaga must fail too. The one difference that is
//! meant, `is_ours`, is counted apart.
//!
//! `naga-oracle msl-variants SHADERS DIR` does the same with the altered modules, DIR/NAME.K.ir, that
//! `bnaga-parity msl-variants` made of each shader.

use crate::options;
use naga::back::msl::{
    self, sampler, BindExternalTextureTarget, BindSamplerTarget, BindTarget, EntryPointResources, Options, PipelineOptions,
    VertexBufferMapping, VertexBufferStepMode,
};
use naga::back::PipelineConstants;
use naga::proc::{BoundsCheckPolicies, BoundsCheckPolicy as Policy};
use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};
use naga::{AddressSpace, ImageClass, Module, ShaderStage, TypeInner};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, panic, path::Path, process::ExitCode};

const VERSIONS: [(u8, u8); 12] =
    [(1, 0), (1, 1), (1, 2), (2, 0), (2, 1), (2, 2), (2, 3), (2, 4), (3, 0), (3, 1), (3, 2), (4, 0)];
const POLICIES: [Policy; 3] = [Policy::Restrict, Policy::ReadZeroSkipWrite, Policy::Unchecked];
/// The vertex formats Metal can read.
const FORMATS: [&str; 42] = [
    "uint8", "uint8x2", "uint8x4", "sint8", "sint8x2", "sint8x4", "unorm8", "unorm8x2", "unorm8x4", "snorm8", "snorm8x2", "snorm8x4",
    "uint16", "uint16x2", "uint16x4", "sint16", "sint16x2", "sint16x4", "unorm16", "unorm16x2", "unorm16x4", "snorm16", "snorm16x2",
    "snorm16x4", "float16", "float16x2", "float16x4", "float32", "float32x2", "float32x3", "float32x4", "uint32", "uint32x2", "uint32x3",
    "uint32x4", "sint32", "sint32x2", "sint32x3", "sint32x4", "unorm10-10-10-2", "snorm10-10-10-2", "unorm8x4-bgra",
];
/// Sets made of random choices, for each shader.
const RANDOM_SETS: u32 = 24;

struct Set {
    label: String,
    options: Options,
    pipeline: PipelineOptions,
}

/// The shader `name` as naga's tests hand it to the back end, and the constants of its test.
fn load(shaders: &Path, name: &str) -> Option<(Module, ModuleInfo, naga_test::Parameters)> {
    let parameters = options::read(shaders, name);
    let mut module = crate::parse(&shaders.join(name)).ok()?;
    let info = options::prepare(&mut module).ok()?;
    let (module, info) =
        naga::back::pipeline_constants::process_overrides(&module, &info, None, &parameters.pipeline_constants).ok()?;
    let (module, info) = (module.into_owned(), info.into_owned());
    Some((module, info, parameters))
}

fn policies(index: Policy, buffer: Policy, image_load: Policy, binding_array: Policy) -> BoundsCheckPolicies {
    BoundsCheckPolicies { index, buffer, image_load, binding_array }
}

/// Slots for everything in the module, numbered as they come.
fn slots(module: &Module, inline: bool, first: u8) -> EntryPointResources {
    let mut out = EntryPointResources { immediates_buffer: Some(30), sizes_buffer: Some(29), ..Default::default() };
    let mut n = first;
    for (_, v) in module.global_variables.iter() {
        let Some(binding) = v.binding else { continue };
        let mut inner = &module.types[v.ty].inner;
        if let TypeInner::BindingArray { base, .. } = *inner {
            if !matches!(module.types[base].inner, TypeInner::Struct { .. }) {
                inner = &module.types[base].inner;
            }
        }
        let mut target = BindTarget { mutable: true, ..Default::default() };
        match *inner {
            TypeInner::Image { class: ImageClass::External, .. } => {
                target.external_texture = Some(BindExternalTextureTarget { planes: [n, n + 1, n + 2], params: n + 3 });
                n += 3;
            }
            TypeInner::Image { .. } => target.texture = Some(n),
            TypeInner::Sampler { .. } if inline => target.sampler = Some(BindSamplerTarget::Inline(n % 3)),
            TypeInner::Sampler { .. } => target.sampler = Some(BindSamplerTarget::Resource(n)),
            _ => target.buffer = Some(n),
        }
        if matches!(module.types[v.ty].inner, TypeInner::BindingArray { .. }) {
            target.buffer = Some(n);
        }
        n += 1;
        out.resources.insert(binding, target);
    }
    out
}

fn samplers() -> Vec<sampler::InlineSampler> {
    use sampler::*;
    vec![
        InlineSampler {
            coord: Coord::Pixel,
            address: [Address::Repeat, Address::MirroredRepeat, Address::ClampToBorder],
            border_color: BorderColor::OpaqueWhite,
            mag_filter: Filter::Linear,
            min_filter: Filter::Nearest,
            mip_filter: Some(Filter::Linear),
            lod_clamp: Some(0.1..1.0e12),
            max_anisotropy: std::num::NonZeroU32::new(8),
            compare_func: CompareFunc::GreaterEqual,
        },
        InlineSampler::default(),
        InlineSampler {
            address: [Address::ClampToZero, Address::ClampToEdge, Address::Repeat],
            border_color: BorderColor::OpaqueBlack,
            mip_filter: Some(Filter::Nearest),
            lod_clamp: Some(0.0..32.0),
            compare_func: CompareFunc::NotEqual,
            ..Default::default()
        },
    ]
}

/// Buffers with an attribute for each input of the vertex shaders, in formats that rarely fit.
fn buffers(module: &Module, seed: u32) -> Vec<VertexBufferMapping> {
    let mut locations = std::collections::BTreeSet::new();
    let mut add = |b: &Option<naga::Binding>| {
        if let Some(naga::Binding::Location { location, .. }) = *b {
            locations.insert(location);
        }
    };
    for e in module.entry_points.iter().filter(|e| e.stage == ShaderStage::Vertex) {
        for a in &e.function.arguments {
            add(&a.binding);
            if let TypeInner::Struct { ref members, .. } = module.types[a.ty].inner {
                members.iter().for_each(|m| add(&m.binding));
            }
        }
    }
    let mut out = [VertexBufferStepMode::ByVertex, VertexBufferStepMode::ByInstance, VertexBufferStepMode::Constant]
        .into_iter()
        .enumerate()
        .map(|(i, step_mode)| VertexBufferMapping { id: i as u32 + 1, stride: 48 + i as u32, step_mode, attributes: vec![] })
        .collect::<Vec<_>>();
    // One more than the shader has.
    locations.insert(99);
    for (i, shader_location) in locations.into_iter().enumerate() {
        // The crate that has the type of formats is not a dependency.
        let format = FORMATS[(i * 7 + seed as usize) % FORMATS.len()];
        let attribute = json!({ "shader_location": shader_location, "offset": i * 16, "format": format });
        out[(i + seed as usize) % 3].attributes.push(serde_json::from_value(attribute).expect("a vertex attribute"));
    }
    out
}

struct Random(u32);

impl Random {
    fn next(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 16) % n
    }
    fn flip(&mut self) -> bool {
        self.next(2) == 0
    }
}

fn sets(module: &Module, name: &str, parameters: &naga_test::Parameters) -> Vec<Set> {
    let mut out: Vec<Set> = vec![];
    let mut own = parameters.msl.clone();
    own.bounds_check_policies = parameters.bounds_check_policies;
    own.mesh_shader_primitive_indices_clamp = parameters.mesh_output_validation;
    own.task_dispatch_limits = parameters.task_limits;
    let own_pipeline = parameters.msl_pipeline.clone();
    let new = Options { lang_version: (4, 0), ..Options::default() };
    let plain = PipelineOptions::default();
    let mut add = |label: String, options: &Options, pipeline: &PipelineOptions| {
        out.push(Set { label, options: options.clone(), pipeline: pipeline.clone() })
    };
    add("test".into(), &own, &own_pipeline);
    for v in VERSIONS {
        add(format!("version {v:?}"), &Options { lang_version: v, ..Options::default() }, &plain);
    }
    for p in POLICIES {
        add(format!("all {p:?}"), &Options { bounds_check_policies: policies(p, p, p, p), ..new.clone() }, &plain);
        add(format!("own, all {p:?}"), &Options { bounds_check_policies: policies(p, p, p, p), ..own.clone() }, &own_pipeline);
        let q = Policy::Unchecked;
        for (what, b) in
            [("index", policies(p, q, q, q)), ("buffer", policies(q, p, q, q)), ("image", policies(q, q, p, q)), ("array", policies(q, q, q, p))]
        {
            add(format!("{what} {p:?}"), &Options { bounds_check_policies: b, ..new.clone() }, &plain);
        }
    }
    add("nothing bound".into(), &Options { fake_missing_bindings: false, ..new.clone() }, &plain);
    let map = |inline, first| -> BTreeMap<String, EntryPointResources> {
        module.entry_points.iter().map(|e| (e.name.clone(), slots(module, inline, first))).collect()
    };
    let bound = Options { fake_missing_bindings: false, per_entry_point_map: map(false, 0), ..new.clone() };
    add("bound".into(), &bound, &plain);
    let inline = Options { per_entry_point_map: map(true, 1), inline_samplers: samplers(), ..bound.clone() };
    add("inline samplers".into(), &inline, &plain);
    add("inline samplers, old".into(), &Options { lang_version: (1, 0), ..inline.clone() }, &plain);
    // A slot of the wrong kind, no slots at all, and one resource missing.
    let mut wrong = bound.clone();
    for r in wrong.per_entry_point_map.values_mut() {
        for t in r.resources.values_mut() {
            *t = BindTarget { sampler: Some(BindSamplerTarget::Resource(3)), ..Default::default() };
        }
    }
    add("wrong kind".into(), &wrong, &plain);
    add("wrong kind, fake".into(), &Options { fake_missing_bindings: true, ..wrong }, &plain);
    let mut empty = bound.clone();
    for r in empty.per_entry_point_map.values_mut() {
        r.resources.values_mut().for_each(|t| *t = BindTarget::default());
    }
    add("empty".into(), &Options { fake_missing_bindings: true, ..empty.clone() }, &plain);
    add("empty, not fake".into(), &empty, &plain);
    let mut missing = bound.clone();
    for r in missing.per_entry_point_map.values_mut() {
        r.resources.pop_last();
        r.sizes_buffer = None;
        r.immediates_buffer = None;
    }
    add("one missing".into(), &missing, &plain);
    let mut unsized_ = bound.clone();
    unsized_.per_entry_point_map.values_mut().for_each(|r| r.sizes_buffer = None);
    add("no sizes".into(), &unsized_, &plain);
    for seed in 0..6 {
        let pulling =
            PipelineOptions { vertex_pulling_transform: true, vertex_buffer_mappings: buffers(module, seed), ..Default::default() };
        add(format!("pulling {seed}"), &new, &pulling);
        if seed == 0 {
            add("mappings, not pulling".into(), &new, &PipelineOptions { vertex_pulling_transform: false, ..pulling });
            add("pulling nothing".into(), &new, &PipelineOptions { vertex_pulling_transform: true, ..Default::default() });
        }
    }
    let points = PipelineOptions { allow_and_force_point_size: true, ..Default::default() };
    add("points".into(), &new, &points);
    add("points, own".into(), &own, &PipelineOptions { allow_and_force_point_size: true, ..own_pipeline.clone() });
    add("spirv-cross".into(), &Options { spirv_cross_compatibility: true, ..new.clone() }, &plain);
    let off = Options {
        zero_initialize_workgroup_memory: false,
        force_loop_bounding: false,
        emit_int_div_checks: false,
        ray_query_initialization_tracking: false,
        mesh_shader_primitive_indices_clamp: false,
        ..new.clone()
    };
    add("everything off".into(), &off, &plain);
    let limits = Some(naga::back::TaskDispatchLimits { max_mesh_workgroups_per_dim: 7, max_mesh_workgroups_total: 100 });
    add("task limits".into(), &Options { task_dispatch_limits: limits, ..new.clone() }, &plain);
    for (i, e) in module.entry_points.iter().enumerate() {
        let one = |options: &Options| (options.clone(), PipelineOptions { entry_point: Some((e.stage, e.name.clone())), ..Default::default() });
        let (o, p) = one(&new);
        add(format!("only entry point {i}"), &o, &p);
        let (o, p) = one(&bound);
        add(format!("only entry point {i}, bound"), &o, &p);
        for v in [(1, 1), (2, 1)] {
            add(format!("only entry point {i}, version {v:?}"), &Options { lang_version: v, ..Options::default() }, &p);
        }
    }
    let nobody = PipelineOptions { entry_point: Some((ShaderStage::Fragment, "nobody".into())), ..Default::default() };
    add("no such entry point".into(), &new, &nobody);
    let mut lengths = PipelineOptions::default();
    for (i, (_, v)) in module.global_variables.iter().enumerate() {
        if let (Some(b), AddressSpace::Storage { .. }) = (v.binding, v.space) {
            lengths.binding_array_length_map.insert(b, i as u32 * 5);
        }
    }
    add("lengths".into(), &Options { bounds_check_policies: policies(POLICIES[1], POLICIES[1], POLICIES[1], POLICIES[1]), ..new.clone() }, &lengths);
    let mut r = Random(name.bytes().fold(7, |h: u32, b| h.wrapping_mul(31).wrapping_add(b as u32)));
    for i in 0..RANDOM_SETS {
        let inline = r.flip();
        let o = Options {
            lang_version: VERSIONS[if r.next(4) == 0 { r.next(12) as usize } else { 7 + r.next(5) as usize }],
            per_entry_point_map: if r.flip() { map(inline, r.next(3) as u8) } else { Default::default() },
            inline_samplers: samplers(),
            spirv_cross_compatibility: r.flip(),
            fake_missing_bindings: r.next(4) != 0,
            bounds_check_policies: policies(
                POLICIES[r.next(3) as usize],
                POLICIES[r.next(3) as usize],
                POLICIES[r.next(3) as usize],
                POLICIES[r.next(3) as usize],
            ),
            zero_initialize_workgroup_memory: r.flip(),
            force_loop_bounding: r.flip(),
            task_dispatch_limits: if r.flip() { limits } else { None },
            mesh_shader_primitive_indices_clamp: r.flip(),
            emit_int_div_checks: r.flip(),
            ray_query_initialization_tracking: r.flip(),
        };
        let p = PipelineOptions {
            entry_point: None,
            allow_and_force_point_size: r.flip(),
            vertex_pulling_transform: r.flip(),
            vertex_buffer_mappings: if r.flip() { buffers(module, r.next(40)) } else { vec![] },
            binding_array_length_map: if r.flip() { lengths.binding_array_length_map.clone() } else { Default::default() },
        };
        add(format!("random {i}"), &o, &p);
    }
    out
}

fn target_json(b: &naga::ResourceBinding, t: &BindTarget) -> Value {
    let (resource, inline) = match t.sampler {
        Some(BindSamplerTarget::Resource(i)) => (Some(i), None),
        Some(BindSamplerTarget::Inline(i)) => (None, Some(i)),
        None => (None, None),
    };
    let external = t.external_texture.as_ref().map(|e| [e.planes[0], e.planes[1], e.planes[2], e.params].map(u32::from));
    json!({
        "group": b.group, "binding": b.binding, "buffer": t.buffer, "texture": t.texture, "sampler": resource, "inline_sampler": inline,
        "external": external, "mutable": t.mutable,
    })
}

fn set_json(s: &Set) -> Value {
    let o = &s.options;
    let p = &s.pipeline;
    let b = &o.bounds_check_policies;
    let checks = [b.index, b.buffer, b.image_load, b.binding_array].map(|p| POLICIES.iter().position(|q| *q == p));
    let limits = o.task_dispatch_limits.map(|l| [l.max_mesh_workgroups_per_dim, l.max_mesh_workgroups_total]);
    let samplers: Vec<Value> = o
        .inline_samplers
        .iter()
        .map(|s| {
            json!({
                "coord": format!("{:?}", s.coord),
                "address": s.address.iter().map(|a| format!("{a:?}")).collect::<Vec<_>>(),
                "border_color": format!("{:?}", s.border_color),
                "mag_filter": format!("{:?}", s.mag_filter),
                "min_filter": format!("{:?}", s.min_filter),
                "mip_filter": s.mip_filter.map(|f| format!("{f:?}")),
                "lod_clamp": s.lod_clamp.as_ref().map(|r| json!({ "start": r.start, "end": r.end })),
                "max_anisotropy": s.max_anisotropy,
                "compare": format!("{:?}", s.compare_func),
            })
        })
        .collect();
    json!({
        "label": s.label,
        "major": o.lang_version.0,
        "minor": o.lang_version.1,
        "entry_points": o.per_entry_point_map.iter().map(|(name, r)| json!({
            "name": name,
            "resources": r.resources.iter().map(|(b, t)| target_json(b, t)).collect::<Vec<_>>(),
            "immediates": r.immediates_buffer,
            "sizes": r.sizes_buffer,
        })).collect::<Vec<_>>(),
        "samplers": samplers,
        "spirv_cross": o.spirv_cross_compatibility,
        "fake": o.fake_missing_bindings,
        "checks": checks,
        "zero": o.zero_initialize_workgroup_memory,
        "bound_loops": o.force_loop_bounding,
        "limits": limits,
        "divisions": o.emit_int_div_checks,
        "track_queries": o.ray_query_initialization_tracking,
        "entry_point": p.entry_point.as_ref().map(|(stage, name)| json!({ "stage": format!("{stage:?}"), "name": name })),
        "points": p.allow_and_force_point_size,
        "pulling": p.vertex_pulling_transform,
        "buffers": p.vertex_buffer_mappings.iter().map(|b| json!({
            "id": b.id, "stride": b.stride, "step_mode": format!("{:?}", b.step_mode),
            "attributes": b.attributes.iter().map(|a| json!({
                "shader_location": a.shader_location, "offset": a.offset, "format": format!("{:?}", a.format),
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "lengths": p.binding_array_length_map.iter().map(|(b, n)| [b.group, b.binding, *n]).collect::<Vec<_>>(),
    })
}

/// A NaN is a null.
fn constants_json(c: &PipelineConstants) -> Value {
    c.iter().map(|(key, value)| json!({ "key": key, "value": value })).collect()
}

pub fn write_options(shaders: &Path, out: &Path) -> ExitCode {
    fs::create_dir_all(out).expect("writable directory");
    for name in options::tests(shaders, &["wgsl"]) {
        let Some((module, _, parameters)) = load(shaders, &name) else { continue };
        let sets: Vec<Value> = sets(&module, &name, &parameters).iter().map(set_json).collect();
        let value = json!({ "constants": constants_json(&parameters.pipeline_constants), "sets": sets });
        fs::write(out.join(format!("{name}.json")), value.to_string()).expect("writable file");
    }
    ExitCode::SUCCESS
}

/// What naga does, in the form `bnaga-parity` writes. `None` is a panic.
fn run(module: &Module, info: &ModuleInfo, s: &Set) -> Option<Value> {
    let made = panic::catch_unwind(|| msl::write_string(module, info, &s.options, &s.pipeline)).ok()?;
    Some(match made {
        Ok((text, t)) => {
            let names: Vec<String> = t
                .entry_point_names
                .iter()
                .map(|n| match n {
                    Ok(name) => format!("ok {name}"),
                    Err(e) => format!("error {e}"),
                })
                .collect();
            json!({ "text": text, "names": names, "error": "" })
        }
        Err(e) => json!({ "text": "", "names": [], "error": e.to_string() }),
    })
}

/// Whether bnaga may write what naga does not: an array of buffers whose length nothing tells, if arrays are trusted.
fn is_ours(s: &Set, theirs: Option<&Value>, ours: Option<&Value>) -> bool {
    let text = |v: Option<&Value>| v.and_then(|v| v["error"].as_str()).map(str::to_owned);
    s.options.bounds_check_policies.binding_array == Policy::Unchecked
        && text(theirs).is_some_and(|e| e.contains("Expected array type, got "))
        && text(ours).is_some_and(|e| e.is_empty())
}

fn problem(theirs: Option<Value>, ours: &Value) -> Option<String> {
    let Some(theirs) = theirs else {
        let failed = ours["error"].as_str().is_some_and(|e| e.starts_with("internal error: "));
        return (!failed).then(|| "naga panics and bnaga does not".into());
    };
    if theirs["error"] != ours["error"] {
        return Some(format!("naga fails with {}, bnaga with {}", theirs["error"], ours["error"]));
    }
    if theirs["names"] != ours["names"] {
        return Some(format!("names {} against {}", theirs["names"], ours["names"]));
    }
    let (Some(a), Some(b)) = (theirs["text"].as_str(), ours["text"].as_str()) else { return Some("bnaga wrote no text".into()) };
    if a == b {
        return None;
    }
    let line = a.lines().zip(b.lines()).position(|(x, y)| x != y).unwrap_or(a.lines().count().min(b.lines().count()));
    Some(format!("line {}\n    naga:  {}\n    bnaga: {}", line + 1, a.lines().nth(line).unwrap_or(""), b.lines().nth(line).unwrap_or("")))
}

/// How many variants of each shader there are, and one in how many sets of options each is written with.
const VARIANTS: usize = 30;
const VARIANT_STEP: usize = 12;

#[derive(Default)]
struct Tally {
    same: usize,
    bad: usize,
    failed: usize,
    panicked: usize,
    /// Modules compared, and modules that naga does not take.
    modules: usize,
    refused: usize,
    /// Written on purpose where naga refuses.
    ours: usize,
}

impl Tally {
    fn count(&mut self, label: &str, s: &Set, theirs: Option<Value>, ours: Option<&Value>) {
        if is_ours(s, theirs.as_ref(), ours) {
            self.ours += 1;
            return;
        }
        let (is_panic, is_error) = (theirs.is_none(), theirs.as_ref().is_some_and(|t| t["error"] != ""));
        match ours.map_or(Some("bnaga wrote nothing".into()), |o| problem(theirs, o)) {
            None => {
                self.same += 1;
                self.failed += usize::from(is_error);
                self.panicked += usize::from(is_panic);
            }
            Some(p) => {
                self.bad += 1;
                println!("{label}: {p}");
            }
        }
    }

    fn add(&mut self, other: Tally) {
        self.same += other.same;
        self.bad += other.bad;
        self.failed += other.failed;
        self.panicked += other.panicked;
        self.modules += other.modules;
        self.refused += other.refused;
        self.ours += other.ours;
    }
}

/// Compares each shader in `shaders`, on a few threads.
fn over(shaders: &Path, what: &str, compare: impl Fn(&str) -> Tally + Sync) -> ExitCode {
    const THREADS: usize = 3;
    // The panics of naga are caught, and counted.
    panic::set_hook(Box::new(|_| {}));
    let names = options::tests(shaders, &["wgsl"]);
    let mut all = Tally::default();
    std::thread::scope(|s| {
        let parts: Vec<_> = (0..THREADS)
            .map(|i| {
                let (names, compare) = (&names, &compare);
                s.spawn(move || {
                    names.iter().skip(i).step_by(THREADS).fold(Tally::default(), |mut t, n| {
                        t.add(compare(n));
                        t
                    })
                })
            })
            .collect();
        parts.into_iter().for_each(|p| all.add(p.join().expect("a comparison that ends")));
    });
    let Tally { same, bad, failed, panicked, modules, refused, ours } = all;
    println!(
        "{same} identical ({failed} of them the same error, {panicked} where naga panics), {bad} different, {ours} that only bnaga writes, from {modules} {what}; naga refuses {refused}"
    );
    ExitCode::from(u8::from(bad > 0 || same == 0))
}

fn read_out(path: &Path) -> Vec<Value> {
    fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn compare(shaders: &Path, dir: &Path) -> ExitCode {
    over(shaders, "shaders", |name| {
        let Some((module, info, parameters)) = load(shaders, name) else { return Tally { refused: 1, ..Default::default() } };
        let mut tally = Tally { modules: 1, ..Default::default() };
        let ours = read_out(&dir.join(format!("{name}.out")));
        for (i, s) in sets(&module, name, &parameters).iter().enumerate() {
            tally.count(&format!("{name}, {}", s.label), s, run(&module, &info, s), ours.get(i));
        }
        tally
    })
}

pub fn compare_variants(shaders: &Path, dir: &Path) -> ExitCode {
    over(shaders, "variants", |name| {
        let mut tally = Tally::default();
        let Some((module, _, parameters)) = load(shaders, name) else { return tally };
        let sets = sets(&module, name, &parameters);
        for k in 0..VARIANTS {
            let Ok(packed) = fs::read(dir.join(format!("{name}.{k}.ir"))) else {
                tally.bad += 1;
                println!("{name}, variant {k}: bnaga did not make it");
                continue;
            };
            let changed = crate::pack::unpack::<Module>(&packed).expect("a packed module");
            let mut validator = Validator::new(ValidationFlags::empty(), Capabilities::all());
            // What is wrong with some makes the validator panic too.
            let Ok(Ok(info)) = panic::catch_unwind(panic::AssertUnwindSafe(|| validator.validate(&changed))) else {
                tally.refused += 1;
                continue;
            };
            tally.modules += 1;
            let ours = read_out(&dir.join(format!("{name}.{k}.out")));
            for (i, s) in sets.iter().skip(k % VARIANT_STEP).step_by(VARIANT_STEP).enumerate() {
                tally.count(&format!("{name}, variant {k}, {}", s.label), s, run(&changed, &info, s), ours.get(i));
            }
        }
        tally
    })
}
