//! Pipelines, with the shaders and layouts they need.
use super::Rng;
use std::fmt::Write as _;

const FEATURES: &[&str] = &[
    "POLYGON_MODE_LINE", "POLYGON_MODE_POINT", "CONSERVATIVE_RASTERIZATION", "DEPTH_CLIP_CONTROL", "DUAL_SOURCE_BLENDING", "MULTIVIEW", "VERTEX_ATTRIBUTE_64BIT",
    "SHADER_F16", "PIPELINE_CACHE", "TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES", "IMMEDIATES", "DEPTH32FLOAT_STENCIL8", "RG11B10UFLOAT_RENDERABLE", "FLOAT32_BLENDABLE",
    "VERTEX_WRITABLE_STORAGE", "FLOAT32_FILTERABLE",
];
const COLORS: &[&str] = &[
    "rgba8unorm", "bgra8unorm", "rgba8unorm-srgb", "r8unorm", "rg8unorm", "rgba16float", "rgba32float", "r32float", "rg32float", "r8uint", "rgba8uint", "r32uint", "rg32uint", "rgba32uint",
    "r8sint", "rgba16sint", "r32sint", "rgba32sint", "rgb10a2unorm", "rgb10a2uint", "rg11b10ufloat", "rgb9e5ufloat", "r16float", "rgba8snorm", "bc1-rgba-unorm", "depth32float", "nv12", "r16unorm",
];
const DEPTHS: &[&str] = &["depth32float", "depth24plus", "depth24plus-stencil8", "depth16unorm", "stencil8", "depth32float-stencil8", "rgba8unorm"];
const COMPARES: &[&str] = &["Never", "Less", "Equal", "LessEqual", "Greater", "NotEqual", "GreaterEqual", "Always"];
const STENCILS: &[&str] = &["Keep", "Zero", "Replace", "Invert", "IncrementClamp", "DecrementWrap"];
const FACTORS: &[&str] = &[
    "Zero", "One", "Src", "OneMinusSrc", "SrcAlpha", "OneMinusSrcAlpha", "Dst", "OneMinusDst", "DstAlpha", "OneMinusDstAlpha", "SrcAlphaSaturated", "Constant", "OneMinusConstant", "Src1", "OneMinusSrc1",
    "Src1Alpha", "OneMinusSrc1Alpha",
];
const OPERATIONS: &[&str] = &["Add", "Subtract", "ReverseSubtract", "Min", "Max"];
const TOPOLOGIES: &[&str] = &["PointList", "LineList", "LineStrip", "TriangleList", "TriangleStrip"];
const VERTICES: &[&str] = &[
    "Uint8", "Uint8x2", "Uint8x4", "Sint8x4", "Unorm8", "Unorm8x4", "Snorm8x2", "Uint16x2", "Sint16x4", "Unorm16x4", "Float16", "Float16x2", "Float16x4", "Float32", "Float32x2", "Float32x3", "Float32x4",
    "Uint32", "Uint32x3", "Sint32x2", "Sint32x4", "Float64", "Float64x3", "Float64x4", "Unorm10_10_10_2", "Unorm8x4Bgra",
];

/// What goes from one stage to the next, or in and out of a pipeline.
#[derive(Clone)]
struct Var {
    location: u64,
    /// f, u or i.
    scalar: char,
    size: u64,
    interpolation: &'static str,
}

impl Var {
    fn new(r: &mut Rng, location: u64) -> Var {
        let scalar = *r.pick(&['f', 'f', 'f', 'u', 'i']);
        let interpolation = if scalar == 'f' { *r.pick(&["", "", "", "@interpolate(flat)", "@interpolate(linear)", "@interpolate(perspective, centroid)", "@interpolate(linear, sample)"]) } else { *r.pick(&["@interpolate(flat)", "@interpolate(flat, either)"]) };
        Var { location, scalar, size: 1 + r.below(4), interpolation }
    }
    fn ty(&self) -> String {
        let scalar = match self.scalar { 'f' => "f32", 'u' => "u32", _ => "i32" };
        if self.size == 1 { scalar.into() } else { format!("vec{}<{scalar}>", self.size) }
    }
    fn vertex_format(&self, r: &mut Rng) -> String {
        let n = if self.size == 1 { String::new() } else { format!("x{}", self.size) };
        if self.size != 3 && r.one_in(4) {
            return format!("{}{}", match self.scalar { 'f' => *r.pick(&["Unorm8", "Snorm16", "Float16"]), 'u' => "Uint8", _ => "Sint16" }, n);
        }
        format!("{}{n}", match self.scalar { 'f' => "Float32", 'u' => "Uint32", _ => "Sint32" })
    }
}

/// Something a shader binds: how WGSL declares and uses it, and what a layout says of it.
#[derive(Clone)]
struct Bound {
    group: u64,
    binding: u64,
    declared: String,
    used: String,
    entry: String,
}

impl Bound {
    fn new(r: &mut Rng, group: u64, binding: u64) -> Bound {
        let n = format!("b{group}_{binding}");
        let count = 1 + r.below(8);
        let (declared, used, entry) = match r.below(11) {
            0..=2 => (format!("var<uniform> {n}: array<vec4<f32>, {count}>;"), format!("_ = {n}[0];"), "uniform".into()),
            3..=4 => (format!("var<storage, read> {n}: array<f32, {count}>;"), format!("_ = {n}[0];"), "readonly".into()),
            5 => (format!("var<storage, read_write> {n}: array<u32>;"), format!("_ = {n}[0];"), "storage".into()),
            6 => (format!("var {n}: texture_2d<f32>;"), format!("_ = textureLoad({n}, vec2(0u), 0);"), (*r.pick(&["texture:unfilterable", "texture"])).into()),
            7 => (format!("var {n}: texture_depth_2d;"), format!("_ = textureDimensions({n});"), "texture:depth".into()),
            8 => (format!("var {n}: sampler;"), format!("_ = {n};"), (*r.pick(&["sampler", "sampler:nonfiltering"])).into()),
            9 => (format!("var {n}: texture_2d_array<u32>;"), format!("_ = textureDimensions({n});"), "texture:uint:D2Array".into()),
            _ => (format!("var {n}: texture_storage_2d<rgba8unorm, write>;"), format!("_ = textureDimensions({n});"), "image:write:rgba8unorm".into()),
        };
        Bound { group, binding, declared: format!("@group({group}) @binding({binding}) {declared}"), used, entry }
    }
}

/// A module with a shader for each stage that go together.
struct Shader {
    name: String,
    attributes: Vec<Var>,
    outputs: Vec<Var>,
    bound: Vec<Bound>,
    has_depth: bool,
    immediates: bool,
}

fn some_vars(r: &mut Rng, most: u64) -> Vec<Var> {
    let mut at = 0;
    let n = r.below(most + 1);
    (0..n).map(|_| { at += 1 + if r.one_in(4) { r.below(3) } else { 0 }; Var::new(r, at - 1) }).collect()
}

fn members(vars: &[Var], interpolated: bool) -> String {
    vars.iter().map(|v| format!("@location({}) {} v{}: {}, ", v.location, if interpolated { v.interpolation } else { "" }, v.location, v.ty())).collect()
}

impl Shader {
    fn new(r: &mut Rng, name: String, out: &mut String, has_immediates: bool) -> Shader {
        let mut s = Shader { name, attributes: some_vars(r, 4), outputs: some_vars(r, 3), bound: vec![], has_depth: r.one_in(8), immediates: has_immediates && r.one_in(2) };
        for _ in 0..r.below(5) {
            let (group, binding) = (r.below(3), r.below(3));
            if s.bound.iter().all(|b| (b.group, b.binding) != (group, binding)) { let b = Bound::new(r, group, binding); s.bound.push(b); }
        }
        let between = some_vars(r, 4);
        let mut taken = between.clone();
        // The fragment shader may take less than there is, and sometimes takes something else.
        if r.one_in(3) { taken.pop(); }
        if r.one_in(8) { let v = Var::new(r, r.0 % 6); if taken.iter().all(|t| t.location != v.location) { taken.push(v); } }
        if r.one_in(8) { if let Some(t) = taken.first_mut() { *t = Var::new(r, t.location); } }
        writeln!(out, "shader {} label={} <<", s.name, s.name).unwrap();
        for b in &s.bound { writeln!(out, "{}", b.declared).unwrap(); }
        if s.immediates { writeln!(out, "var<immediate> now: vec4<f32>;").unwrap(); }
        writeln!(out, "override scale: f32 = 1.0;\n@id(7) override count: u32{};", if r.one_in(6) { "" } else { " = 2u" }).unwrap();
        let mut used = [String::new(), String::new(), String::new()];
        for b in &s.bound { for u in &mut used { if !r.one_in(3) { *u += &b.used; } } }
        if s.immediates { for u in &mut used { if !r.one_in(3) { *u += "_ = now;"; } } }
        if r.one_in(3) { for u in &mut used { *u += "_ = scale;"; } }
        if r.one_in(3) { for u in &mut used { *u += "_ = count;"; } }
        writeln!(out, "struct Between {{ {} @builtin(position) p: vec4<f32>, {} }}", if r.one_in(6) { "@invariant" } else { "" }, members(&between, true)).unwrap();
        writeln!(out, "@vertex fn vs({}) -> Between {{ var o: Between; {} return o; }}", members(&s.attributes, false), used[0]).unwrap();
        let depth = if s.has_depth { "@builtin(frag_depth) depth: f32," } else { "" };
        let gives = s.has_depth || !s.outputs.is_empty();
        if gives { writeln!(out, "struct Out {{ {depth} {} }}", members(&s.outputs, false)).unwrap(); }
        let answer = if gives { ("-> Out", "var o: Out; return o;") } else { ("", "") };
        writeln!(out, "@fragment fn fs({}) {} {{ {} {} }}", members(&taken, true), answer.0, used[1], answer.1).unwrap();
        writeln!(out, "@compute @workgroup_size({}) fn cs() {{ {} }}", r.pick(&["1", "8, 8", "count", "256", "count, 129"]), used[2]).unwrap();
        writeln!(out, ".").unwrap();
        s
    }

    /// Lines for a layout that the shader fits, or nearly.
    fn layout(&self, r: &mut Rng, name: &str, out: &mut String) {
        let wrong = r.below(self.bound.len() as u64 * 2 + 1) as usize;
        let mut groups = vec![];
        for g in 0..3 {
            let mut entries = vec![];
            for (i, b) in self.bound.iter().enumerate().filter(|(_, b)| b.group == g) {
                let mut visible = "VERTEX|FRAGMENT|COMPUTE".to_string();
                if ["storage", "image:write:rgba8unorm"].contains(&b.entry.as_str()) { visible = "FRAGMENT|COMPUTE".into(); }
                let mut entry = b.entry.clone();
                if i == wrong {
                    match r.below(5) {
                        0 => visible = (*r.pick(&["VERTEX", "FRAGMENT", "COMPUTE"])).into(),
                        1 => entry = Bound::new(r, 0, 0).entry,
                        2 => entry += &format!(":min{}", r.pick(&[4, 16, 64, 1000])),
                        3 => entry += r.pick(&[":dynamic", ":ms", "*2"]),
                        _ => continue,
                    }
                }
                entries.push(format!("{}:{visible}:{entry}", b.binding));
            }
            if r.one_in(5) { entries.push("9:VERTEX:uniform".into()); }
            groups.push(if entries.is_empty() && r.one_in(2) { "-".to_string() } else { writeln!(out, "layout {name}g{g} {}", entries.join(" ")).unwrap(); format!("{name}g{g}") });
        }
        if self.bound.iter().all(|b| b.group != 2) && r.one_in(2) { groups.pop(); }
        writeln!(out, "pipelinelayout {name} {} label={name}{}", groups.join(" "), if self.immediates { format!(" immediates={}", r.pick(&[16, 16, 8, 32])) } else { String::new() }).unwrap();
    }

    fn target(&self, r: &mut Rng, v: &Var) -> String {
        let all: &[&str] = match v.scalar { 'f' => &["rgba8unorm", "bgra8unorm", "rgba16float", "r8unorm", "rgb10a2unorm"], 'u' => &["rgba8uint", "r32uint", "rgba16uint"], _ => &["rgba8sint", "r32sint", "rgba32sint"] };
        let format = if v.size == 4 || v.scalar != 'f' && r.one_in(2) { *r.pick(all) } else { match v.scalar { 'f' => "r8unorm", 'u' => "r32uint", _ => "r32sint" } };
        if v.scalar == 'f' && r.one_in(3) { format!("{format}/ALL/{}/{}", blend(r, 13), blend(r, 13)) } else { format!("{format}/ALL") }
    }
}

/// Of the first `factors`; the last ones need a second source.
fn blend(r: &mut Rng, factors: usize) -> String {
    let op = *r.pick(OPERATIONS);
    if op == "Min" || op == "Max" { return format!("One-{op}-One"); }
    format!("{}-{op}-{}", r.pick(&FACTORS[..factors]), r.pick(&FACTORS[..factors]))
}

/// The stride, how it steps, and the format, location and offset of each attribute.
type Buffer = (u64, char, Vec<(String, u64, u64)>);

struct Pipeline {
    keys: Vec<(&'static str, String)>,
    words: Vec<&'static str>,
    buffers: Vec<Option<Buffer>>,
    targets: Vec<String>,
}

impl Pipeline {
    fn set(&mut self, k: &'static str, v: impl ToString) { self.unset(k); self.keys.push((k, v.to_string())); }
    fn unset(&mut self, k: &str) { self.keys.retain(|x| x.0 != k); }

    fn for_shader(r: &mut Rng, s: &Shader, names: &[String]) -> Pipeline {
        let mut p = Pipeline { keys: vec![("vmodule", s.name.clone())], words: vec![], buffers: vec![], targets: vec![] };
        // The attributes, in one or more buffers
        let mut buffer: Vec<(String, u64, u64)> = vec![];
        let mut offset = 0;
        let close = |p: &mut Pipeline, buffer: &mut Vec<_>, offset: &mut u64, r: &mut Rng| {
            p.buffers.push(if buffer.is_empty() { None } else { Some(((*offset).max(4) + 4 * r.below(2), if r.one_in(4) { 'i' } else { 'v' }, std::mem::take(buffer))) });
            *offset = 0;
        };
        for a in &s.attributes {
            buffer.push((a.vertex_format(r), a.location, offset));
            offset += 16;
            if r.one_in(3) { close(&mut p, &mut buffer, &mut offset, r); }
        }
        if !buffer.is_empty() || r.one_in(4) { close(&mut p, &mut buffer, &mut offset, r); }
        let has_fragment = !r.one_in(10);
        if has_fragment {
            p.set("fmodule", &s.name);
            let mut out = s.outputs.iter().peekable();
            let last = s.outputs.last().map_or(0, |o| o.location + 1);
            for at in 0..last { let t = if out.peek().is_some_and(|o| o.location == at) { s.target(r, out.next().unwrap()) } else { "-".into() }; p.targets.push(t); }
        }
        if s.has_depth || p.targets.iter().all(|t| t == "-") || r.one_in(3) {
            p.set("depth", r.pick(&["depth32float", "depth24plus-stencil8", "depth16unorm"]));
            p.set("depthwrite", r.pick(&["true", "false"]));
            p.set("depthcompare", r.pick(COMPARES));
            if p.keys.iter().any(|k| k.1 == "depth24plus-stencil8") && r.one_in(2) { p.set("front", face(r)); if r.one_in(2) { p.set("back", face(r)); } }
        }
        if r.one_in(4) { p.set("topology", r.pick(TOPOLOGIES)); }
        if r.one_in(4) { p.set("cull", r.pick(&["Front", "Back"])); }
        if r.one_in(6) { p.words.push("cw"); }
        if r.one_in(6) {
            p.set("samples", 4);
            if r.one_in(2) { p.words.push("alphacoverage"); }
            if r.one_in(2) { p.set("mask", 5); }
        }
        if r.one_in(3) { p.set("layout", r.pick(names)); }
        if r.one_in(4) { p.set("vconstants", "scale:2.5,7:4"); }
        p
    }

    /// Something else in one place, which is mostly wrong.
    fn change(&mut self, r: &mut Rng, shaders: &[Shader], layouts: &[String]) {
        let n = self.buffers.len() as u64;
        match r.below(34) {
            0 => { let t = format!("{}/ALL", r.pick(COLORS)); self.some_target(r, t); }
            1 => { let t = format!("rgba8unorm/{}", r.pick(&["0", "16", "RED", "0x80000001", "RED|GREEN"])); self.some_target(r, t); }
            2 => { let t = format!("{}/ALL/{}/{}", r.pick(COLORS), blend(r, 17), blend(r, 17)); self.some_target(r, t); }
            3 => { let t = format!("rgba8unorm/ALL/{}-{}-{}/{}", r.pick(FACTORS), r.pick(OPERATIONS), r.pick(FACTORS), blend(r, 17)); self.targets = vec![t]; if r.one_in(3) { self.targets.push("-".into()); } }
            4 => self.targets.push(format!("{}/ALL", r.pick(COLORS))),
            5 => { self.targets.pop(); }
            6 => self.targets.resize(1 + r.below(10) as usize, "rgba8unorm/ALL".into()),
            7 => self.targets.resize(1 + r.below(8) as usize, r.pick(&["rgba32float/ALL", "rgba16float/0", "-", "rgba8unorm/0"]).to_string()),
            8..=14 if n > 0 => {
                let at = r.below(n) as usize;
                let Some(b) = &mut self.buffers[at] else { self.buffers[at] = Some((*r.pick(&[0, 4, 16, 2, 2048, 2052, 1 << 33]), 'v', vec![])); return };
                let which = r.below(b.2.len().max(1) as u64) as usize;
                match r.below(8) {
                    0 => b.0 = *r.pick(&[0, 0, 1, 2, 4, 6, 8, 12, 2048, 2049, 2052, 4096, 1 << 32]),
                    1 => if let Some(a) = b.2.get_mut(which) { a.2 = *r.pick(&[1, 2, 3, 4, 8, 2044, 2048, 0x10000000, 0xFFFF_FFF0]) },
                    2 => if let Some(a) = b.2.get_mut(which) { a.1 = *r.pick(&[0, 1, 2, 3, 15, 16, 17, 40, 0xFFFF_FFFF]) },
                    3 | 4 => if let Some(a) = b.2.get_mut(which) { a.0 = r.pick(VERTICES).to_string() },
                    5 => { b.2.pop(); }
                    6 => b.2.push((r.pick(VERTICES).to_string(), r.below(17), 4 * r.below(3))),
                    _ => { self.buffers[at] = None; }
                }
            }
            8 => self.buffers.resize(r.below(18) as usize, None),
            9..=10 => { let many = 1 + r.below(18); self.buffers.push(Some((64, 'v', (0..many).map(|i| ("Float32".into(), i, 0)).collect()))); }
            11 => self.set("strip", r.pick(&["Uint16", "Uint32"])),
            12 => { self.set("strip", r.pick(&["Uint16", "Uint32"])); self.set("topology", r.pick(TOPOLOGIES)); }
            13..=15 => self.words.push(r.pick(&["unclipped", "conservative"])),
            16 => self.set("polygon", r.pick(&["Line", "Point", "Fill"])),
            17 => { self.set("polygon", r.pick(&["Line", "Point"])); self.words.push("conservative"); }
            18..=19 => self.set("samples", r.pick(&[0, 1, 2, 3, 4, 5, 8, 16, 32, 33, 64])),
            20 => { self.set("depth", r.pick(DEPTHS)); }
            21 => { let k = *r.pick(&["depthwrite", "depthcompare"]); self.unset(k); }
            22 => { self.set("depth", r.pick(DEPTHS)); self.set("front", face(r)); self.set("stencilwrite", r.pick(&[0, 1, 255])); self.set("stencilread", r.pick(&[0, 255])); }
            23 => { self.set("depth", "depth32float"); self.set("depthwrite", "true"); self.set("depthcompare", "Less"); self.set("bias", r.pick(&[0u32, 1, 0xFFFF_FFFF])); self.set("slope", r.pick(&["0", "1.5"])); self.set("biasclamp", r.pick(&["0", "0.5"])); self.set("topology", r.pick(TOPOLOGIES)); }
            24..=25 => self.set("multiview", r.pick(&["0", "1", "2", "3", "5", "7", "255", "0x80000000"])),
            26 => { let k = *r.pick(&["ventry", "fentry"]); self.set(k, r.pick(&["vs", "fs", "cs", "nothing"])); }
            27..=28 => { let k = *r.pick(&["vmodule", "fmodule"]); self.set(k, &r.pick(shaders).name); }
            29 => { let k = *r.pick(&["vconstants", "fconstants"]); self.set(k, r.pick(&["scale:1", "count:1", "7:5", "7:-1", "7:1.5", "7:4294967296", "scale:1e300", "none:1", "scale:NaN,7:1", "7:2,scale:inf"])); }
            30 => self.unset("layout"),
            31 => self.set("layout", r.pick(layouts)),
            32 => self.set("cache", "k"),
            _ => { self.unset("fmodule"); self.unset("depth"); }
        }
    }

    fn some_target(&mut self, r: &mut Rng, t: String) {
        if self.targets.is_empty() { self.targets.push(t) } else { let i = r.below(self.targets.len() as u64) as usize; self.targets[i] = t; }
    }

    fn line(&self, name: &str) -> String {
        let mut out = format!("render {name} label={name}");
        for (k, v) in &self.keys { write!(out, " {k}={v}").unwrap(); }
        for w in &self.words { write!(out, " {w}").unwrap(); }
        if !self.buffers.is_empty() {
            let all: Vec<String> = self.buffers.iter().map(|b| match b {
                None => "-".into(),
                Some((stride, step, attributes)) => format!("{stride}/{step}{}", attributes.iter().map(|a| format!("/{}@{}+{}", a.0, a.1, a.2)).collect::<String>()),
            }).collect();
            write!(out, " buffers={}", all.join(",")).unwrap();
        }
        if !self.targets.is_empty() { write!(out, " targets={}", self.targets.join(",")).unwrap(); }
        out
    }
}

fn face(r: &mut Rng) -> String { format!("{}-{}-{}-{}", r.pick(COMPARES), r.pick(STENCILS), r.pick(STENCILS), r.pick(STENCILS)) }

fn compute(r: &mut Rng, name: &str, shaders: &[Shader], layouts: &[String]) -> String {
    let mut out = format!("compute {name} label={name} module={}", r.pick(shaders).name);
    if r.one_in(2) { write!(out, " entry={}", if r.one_in(6) { "vs" } else { "cs" }).unwrap(); }
    if r.one_in(2) { write!(out, " layout={}", r.pick(layouts)).unwrap(); }
    if r.one_in(3) { write!(out, " constants={}", r.pick(&["7:1", "7:8", "7:0", "7:257", "count:2", "scale:2", "scale:0.5,7:3", "7:-2"])).unwrap(); }
    if r.one_in(8) { out += " cache=k"; }
    if r.one_in(6) { out += " nozero"; }
    out
}

pub fn file(r: &mut Rng) -> String {
    let mut out = format!("instance flags={}\nadapter\n", r.pick(&["", "VALIDATION_INDIRECT_CALL", "STRICT_WEBGPU_COMPLIANCE", "DEBUG|VALIDATION"]));
    let strict = out.contains("STRICT");
    let features: Vec<&str> = FEATURES.iter().copied().filter(|f| r.one_in(if f.starts_with("TEXTURE_ADAPTER") { 10 } else { 2 }) && !(strict && !["DUAL_SOURCE_BLENDING", "DEPTH_CLIP_CONTROL", "SHADER_F16", "DEPTH32FLOAT_STENCIL8", "RG11B10UFLOAT_RENDERABLE", "FLOAT32_BLENDABLE", "FLOAT32_FILTERABLE"].contains(f))).collect();
    let has_immediates = features.contains(&"IMMEDIATES");
    let mut limits = vec![];
    if has_immediates { limits.push("max_immediate_size:64".to_string()); }
    if r.one_in(4) {
        limits.push(r.pick(&["max_vertex_buffers:2", "max_vertex_attributes:3", "max_color_attachments:4", "max_color_attachment_bytes_per_sample:8", "max_bind_groups_plus_vertex_buffers:3", "max_buffers_and_acceleration_structures_per_shader_stage:2", "max_bind_groups:2", "max_vertex_buffer_array_stride:32", "max_inter_stage_shader_variables:3", "max_compute_workgroup_size_x:4", "max_compute_invocations_per_workgroup:32"]).to_string());
    }
    writeln!(out, "device d features={} limits={}", features.join("|"), limits.join(",")).unwrap();
    if features.contains(&"PIPELINE_CACHE") || r.one_in(4) { writeln!(out, "cache k").unwrap(); }
    let mut shaders = vec![];
    let mut layouts = vec![];
    for i in 0..4 {
        let s = Shader::new(r, format!("s{i}"), &mut out, has_immediates);
        for k in 0..2 { let name = format!("y{i}{k}"); s.layout(r, &name, &mut out); layouts.push(name); }
        shaders.push(s);
    }
    let mut made = vec![];
    for i in 0..50 {
        let name = format!("p{i}");
        if r.one_in(5) {
            writeln!(out, "{}", compute(r, &name, &shaders, &layouts)).unwrap();
        } else {
            let k = r.below(4) as usize;
            let mut p = Pipeline::for_shader(r, &shaders[k], &layouts[k * 2..k * 2 + 2]);
            for _ in 0..*r.pick(&[0, 1, 1, 1, 1, 1, 2]) { p.change(r, &shaders, &layouts); }
            writeln!(out, "{}", p.line(&name)).unwrap();
        }
        made.push(name);
        if r.one_in(3) {
            writeln!(out, "getlayout l{i} {} {}", r.pick(&made), r.below(6)).unwrap();
            if r.one_in(3) { writeln!(out, "pipelinelayout yl{i} l{i}").unwrap(); }
            if r.one_in(2) { writeln!(out, "drop l{i}").unwrap(); }
        }
        if r.one_in(4) { let at = r.below(made.len() as u64) as usize; writeln!(out, "drop {}", made.remove(at)).unwrap(); if made.is_empty() { made.push("p".into()); } }
        if r.one_in(40) { writeln!(out, "drop {}", r.pick(&layouts)).unwrap(); }
    }
    out
}
