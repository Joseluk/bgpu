//! Render passes and bundles, mostly right but for one thing here and there.
use super::Rng;
use std::fmt::Write as _;

const FEATURES: &[&str] = &[
    "TIMESTAMP_QUERY", "TIMESTAMP_QUERY_INSIDE_PASSES", "PIPELINE_STATISTICS_QUERY", "IMMEDIATES", "MULTI_DRAW_INDIRECT_COUNT", "MULTIVIEW", "SELECTIVE_MULTIVIEW", "TEXTURE_FORMAT_16BIT_NORM",
];

/// What the pipelines of a pass draw on: the views, the formats, the depth format and the samples.
struct Target {
    colors: &'static [&'static str],
    formats: &'static str,
    depth: Option<(&'static str, &'static str)>,
    samples: u32,
    views: u32,
}

const TARGETS: &[Target] = &[
    Target { colors: &["a"], formats: "rgba8unorm", depth: None, samples: 1, views: 0 },
    Target { colors: &["m"], formats: "rgba8unorm", depth: None, samples: 4, views: 0 },
    Target { colors: &["a"], formats: "rgba8unorm", depth: Some(("zs", "depth24plus-stencil8")), samples: 1, views: 0 },
    Target { colors: &[], formats: "", depth: Some(("z", "depth32float")), samples: 1, views: 0 },
    Target { colors: &["h", "-", "r"], formats: "rgba16float,-,r8unorm", depth: None, samples: 1, views: 0 },
    Target { colors: &["v3"], formats: "rgba16float", depth: None, samples: 1, views: 0 },
    Target { colors: &["l2"], formats: "rgba8unorm", depth: None, samples: 1, views: 3 },
    Target { colors: &["b"], formats: "rgba8unorm", depth: None, samples: 1, views: 0 },
];

/// The last letter of the entry points of each pair. Digits would make them look like names of the back end.
const STAGES: [char; 4] = ['a', 'b', 'c', 'd'];
const SHADERS: &str = "\
shader sh <<
struct Late { a: array<vec4f, 4> }
@group(0) @binding(0) var<uniform> u: vec4f;
@group(1) @binding(0) var<storage, read> late: Late;
@group(1) @binding(1) var t: texture_2d<f32>;
@group(1) @binding(2) var<storage, read_write> w: array<u32>;
struct Out { @location(0) a: vec4f, @location(2) c: vec4f }
@vertex fn va(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(f32(i)); }
@vertex fn vb(@location(0) p: vec2f) -> @builtin(position) vec4f { return p.xyxy + u; }
@vertex fn vc(@location(0) p: vec2f, @location(1) q: vec4f) -> @builtin(position) vec4f { return p.xyxy + q + late.a[0]; }
@fragment fn fa() -> Out { return Out(vec4f(1.0), vec4f(1.0)); }
@fragment fn fb() -> Out { return Out(u, u); }
@fragment fn fc() -> Out { w[0] = 1u; return Out(textureLoad(t, vec2u(), 0), late.a[1]); }
.
";
const IMMEDIATES: &str = "\
shader si <<
struct Now { a: vec2f, @align(16) b: vec4f }
var<immediate> now: Now;
struct Out { @location(0) a: vec4f, @location(2) c: vec4f }
@vertex fn vd() -> @builtin(position) vec4f { return now.b; }
@fragment fn fd() -> Out { return Out(now.a.xyxy, now.b); }
.
";

struct Made {
    has_immediates: bool,
    has_multiview: bool,
    has_times: bool,
    is_strict: bool,
    /// The groups made with the layouts of pipelines that have derived ones.
    bundles: Vec<(String, usize)>,
}

fn targets(t: &Target, blend: bool) -> String {
    let list: Vec<String> = t.formats.split(',').filter(|f| !f.is_empty()).map(|f| if f == "-" { f.into() } else if blend { format!("{f}/ALL/Constant-Add-One/One-Add-One") } else { f.into() }).collect();
    list.join(",")
}

/// Pipelines are named by their target, their shaders, and a letter: n for normal, b for blending with a constant, s for strips
/// and d for a derived layout.
fn pipelines(out: &mut String, m: &Made) {
    for (i, t) in TARGETS.iter().enumerate() {
        if t.views > 0 && !m.has_multiview { continue; }
        let mut state = String::new();
        if let Some((_, format)) = t.depth { write!(state, " depth={format} depthwrite=true depthcompare=Less").unwrap(); if format.contains("stencil") { state += " front=Equal-Keep-Keep-Replace"; } }
        if t.samples > 1 { write!(state, " samples={}", t.samples).unwrap(); }
        if t.views > 0 { write!(state, " multiview={}", t.views).unwrap(); }
        for (k, buffers, layout) in [(0, "", "pl0"), (1, "8/v/Float32x2@0+0", "pl1"), (2, "8/v/Float32x2@0+0,-,16/i/Float32x4@1+0", "pl2"), (3, "", "pl3")] {
            if k == 3 && !m.has_immediates { continue; }
            let shader = if k == 3 { "si" } else { "sh" };
            for kind in ["n", "b", "s", "d"] {
                if kind == "b" && t.formats.is_empty() { continue; }
                let mut line = format!("render p{i}{k}{kind} label=p{i}{k}{kind} vmodule={shader} ventry=v{}{state}", STAGES[k]);
                if kind != "d" { write!(line, " layout={layout}").unwrap(); }
                if !t.formats.is_empty() { write!(line, " fmodule={shader} fentry=f{} targets={}", STAGES[k], targets(t, kind == "b")).unwrap(); }
                if !buffers.is_empty() { write!(line, " buffers={buffers}").unwrap(); }
                if kind == "s" { line += " topology=TriangleStrip strip=Uint16"; }
                writeln!(out, "{line}").unwrap();
            }
        }
    }
}

/// The calls that a pass or a bundle takes, for pipelines of target `t`.
fn draws(r: &mut Rng, out: &mut String, m: &Made, who: &str, t: usize, in_bundle: bool, mistakes: u64) {
    let shaders: &[u32] = if m.has_immediates { &[0, 1, 2, 3] } else { &[0, 1, 2] };
    for _ in 0..1 + r.below(4) {
        let k = *r.pick(shaders);
        let kind = *r.pick(&["n", "n", "n", "s", if in_bundle || TARGETS[t].formats.is_empty() { "n" } else { "b" }, "d"]);
        let other = if r.one_in(mistakes) { r.below(TARGETS.len() as u64) as usize } else { t };
        let mut set = vec![format!("pipeline p{other}{k}{kind}")];
        if kind == "b" && !r.one_in(mistakes) { set.push(format!("blend {} 0.5 0 1", r.below(2))); }
        let derived = if kind == "d" { format!("d{t}{k}") } else { String::new() };
        if k == 1 { set.push(if kind == "d" { format!("group 0 {derived}0") } else { format!("group 0 g0 {}", if r.one_in(mistakes) { *r.pick(&["100", "768"]) } else { *r.pick(&["0", "256", "512"]) }) }); }
        if k == 2 { set.push(if kind == "d" { format!("group 1 {derived}1") } else { format!("group 1 {}", if r.one_in(mistakes) { "g1small" } else { "g1" }) }); }
        if k == 1 || k == 2 { set.push(format!("vertex 0 {}", r.pick(&["vb 0", "vb 0", "vb 0+64", "vb 32", "vb 8+64"]))); }
        if k == 2 { set.push(format!("vertex 2 {}", r.pick(&["vb 0", "vb 0+64", "vs 0+32", "vb 64+48"]))); }
        if k == 3 { set.push("immediates 0 8".into()); set.push("immediates 16 16".into()); if r.one_in(3) { set.push("immediates 0 32".into()); } }
        let wants_index = r.one_in(2);
        if wants_index { set.push(format!("index ib {} {}", if kind == "s" { "Uint16" } else { *r.pick(&["Uint16", "Uint32"]) }, r.pick(&["0", "0+48", "16", "8+36"]))); }
        // In any order, and sometimes without one of them.
        while !set.is_empty() {
            let line = set.remove(r.below(set.len() as u64) as usize);
            if !r.one_in(mistakes) { writeln!(out, "{who}.{line}").unwrap(); }
        }
        for _ in 0..1 + r.below(3) {
            if r.one_in(mistakes) { mistake(r, out, who, in_bundle); }
            if wants_index {
                match r.below(4) {
                    0 | 1 => writeln!(out, "{who}.drawindexed {} {} {} {} {}", r.below(7), r.below(3), r.below(3), r.pick(&["0", "0", "1", "-2"]), r.below(2)).unwrap(),
                    2 => writeln!(out, "{who}.indirect DrawIndexed ia {}", 20 * r.below(4)).unwrap(),
                    _ if in_bundle => {}
                    _ => writeln!(out, "{who}.multi DrawIndexed {} {} {}", r.pick(&["ia", "ib2"]), 4 * r.below(4), r.below(5)).unwrap(),
                }
            } else {
                match r.below(6) {
                    0..=2 => writeln!(out, "{who}.draw {} {} {} {}", r.below(5), r.below(3), r.below(3), r.below(2)).unwrap(),
                    3 => writeln!(out, "{who}.indirect Draw ia {}", 16 * r.below(5)).unwrap(),
                    _ if in_bundle => {}
                    4 => writeln!(out, "{who}.multi Draw {} {} {}", r.pick(&["ia", "ib2"]), 4 * r.below(4), r.below(6)).unwrap(),
                    // Keep overruns aligned. At 253 bgpu reports misalignment first, which wgpu doesn't check.
                    _ => writeln!(out, "{who}.counted {} ib2 {} ib2 {} {}", r.pick(&["Draw", "DrawIndexed"]), 4 * r.below(4), r.pick(&[0, 4, 100, 260, 256]), r.below(5)).unwrap(),
                }
            }
        }
    }
}

/// A call that is wrong, or at least strange.
fn mistake(r: &mut Rng, out: &mut String, who: &str, in_bundle: bool) {
    let common = ["pop", "group 0 g1", "group 1 g0 0", "group 7 g1", "group 4 g1", "group 0 g0", "group 0 g0 0 0", "group 0 - 5", "group 1 -", "vertex 0 - 0", "vertex 0 - 4", "vertex 0 - 0+4", "vertex 9 vb 0", "vertex 3 vb 0",
        "vertex 0 vb 2", "vertex 0 vb 300", "vertex 0 vb 200+100", "vertex 0 vb 256", "vertex 0 ia 0", "vertex 0 vb 0+0", "index vb Uint16 0", "index ib Uint16 1", "index ib Uint32 2", "index ib Uint32 0+1000", "index ib Uint32 0+2",
        "indirect Draw ia 2", "indirect Draw ia 1000", "indirect Draw vb 0", "immediates 0 80", "immediates 2 4", "draw 1000 1 0 0", "draw 3 1000 0 0", "draw 4294967295 1 4294967295 0", "drawindexed 1000 1 0 0 0", "push x",
        "group 2 gw", "group 0 gone", "vertex 0 gonebuffer 0", "pipeline gonepipeline", "drawindexed 3 1 0 0 0", "marker m"];
    let pass = ["viewport 0 0 4 4 0 1", "viewport -1 0 4 4 0 1", "viewport 0 0 -1 4 0 1", "viewport 0 0 9000 4 0 1", "viewport 16000 0 4000 4 0 1", "viewport 0 0 4 4 0.9 0.1", "viewport 0 0 4 4 0 2", "scissor 0 0 4 4", "scissor 1 0 4 4",
        "scissor 0 4294967295 1 1", "stencil 300", "occlusion 0", "occlusion 1", "occlusion 99", "endocclusion", "begin qs 0", "begin qo 0", "begin qs 99", "stop", "timestamp qt 5", "timestamp qt 6", "timestamp qo 0", "timestamp qt 99", "drawmesh 1 1 1",
        "indirect DrawMeshTasks ia 0", "multi Draw ia 0 0", "multi Draw ia 0 100", "counted Draw ia 0 vb 0 1", "counted Draw ia 0 ia 0 100", "counted Draw ia 0 ia 2000 1", "timestamp goneset 0", "bundles gonebundle"];
    let all: Vec<&str> = if in_bundle { common.to_vec() } else { common.iter().chain(&pass).copied().collect() };
    writeln!(out, "{who}.{}", r.pick(&all)).unwrap();
}

fn color(r: &mut Rng, m: &Made, view: &str, mistakes: u64) -> String {
    if view == "-" { return "-".into(); }
    let other = if m.is_strict && !r.one_in(mistakes) { "load" } else { "dontcare" };
    let load = *r.pick(&["load", "load", "clear", "clear:1;0;0.25;1", other]);
    let store = *r.pick(&["store", "store", "discard"]);
    let view = if r.one_in(mistakes) { *r.pick(&["b", "z", "s2", "nr", "l2", "mip", "gone", "tr", "h"]) } else { view };
    let mut out = format!("{view}/{load}/{store}");
    if view == "m" && !r.one_in(3) { write!(out, "/>{}", if r.one_in(mistakes) { *r.pick(&["m", "s2", "h", "nr", "v3", "gone", "l2", "tr"]) } else { "b" }).unwrap(); }
    if (view == "v3") != r.one_in(mistakes) { write!(out, "/#{}", if r.one_in(mistakes) { 9 } else { r.below(4) }).unwrap(); }
    out
}

fn depth(r: &mut Rng, m: &Made, view: &str, mistakes: u64) -> String {
    let view = if r.one_in(mistakes) { *r.pick(&["zs", "z", "a", "s8", "gone", "ztr"]) } else { view };
    let mut channel = |has: bool, value: &str| -> String {
        if !has && !r.one_in(mistakes) { return "-/-/rw".into(); }
        if r.one_in(mistakes) { return r.pick(&["load/-/rw", "-/store/rw", "load/store/ro", "clear/store/rw", "clear:2/store/rw", "-/store/ro", "clear:0/-/rw"]).to_string(); }
        if r.one_in(20) { return "-/-/ro".into(); }
        format!("{}/{}/rw", r.pick(&["load", &format!("clear:{value}"), if m.is_strict { "load" } else { "dontcare" }]), r.pick(&["store", "discard"]))
    };
    let d = channel(view != "s8", "0.5");
    let s = channel(view != "z", "258");
    format!("{view}/{d}/{s}")
}

fn pass(r: &mut Rng, out: &mut String, m: &Made, encoder: &str, who: &str, mistakes: u64) {
    let mut t = r.below(TARGETS.len() as u64) as usize;
    if TARGETS[t].views > 0 && !m.has_multiview { t = 0; }
    let target = &TARGETS[t];
    let mut line = format!("{encoder}.render {who} label={who}");
    let mut colors: Vec<String> = target.colors.iter().map(|v| color(r, m, v, mistakes)).collect();
    if r.one_in(mistakes) { colors.push(color(r, m, "b", mistakes)); }
    if r.one_in(mistakes * 3) { colors.resize(9, "-".into()); }
    if !colors.is_empty() { write!(line, " colors={}", colors.join(",")).unwrap(); }
    if let Some((view, _)) = target.depth { write!(line, " depth={}", depth(r, m, view, mistakes)).unwrap(); } else if r.one_in(mistakes) { write!(line, " depth={}", depth(r, m, "zs", mistakes)).unwrap(); }
    if target.views > 0 { write!(line, " multiview={}", if r.one_in(mistakes) { *r.pick(&["1", "2", "5", "7", "0"]) } else { "3" }).unwrap(); }
    if r.one_in(5) && (m.has_times || r.one_in(mistakes)) { write!(line, " ts={}", if r.one_in(mistakes) { *r.pick(&["qt:-:-", "qt:0:0", "qo:0:1", "qt:0:99", "goneset:0:1"]) } else { *r.pick(&["qt:0:1", "qt:-:3", "qt:2:-", "qt:3:0"]) }).unwrap(); }
    if r.one_in(3) { write!(line, " occlusion={}", if r.one_in(mistakes) { "qt" } else { "qo" }).unwrap(); }
    writeln!(out, "{line}").unwrap();
    let has_occlusion = line.contains("occlusion=qo") && r.one_in(2);
    if has_occlusion { writeln!(out, "{who}.occlusion {}", r.below(3)).unwrap(); }
    let grouped = r.one_in(5);
    if grouped { writeln!(out, "{who}.push group").unwrap(); }
    let fitting: Vec<&String> = m.bundles.iter().filter(|b| b.1 == t).map(|b| &b.0).collect();
    for _ in 0..1 + r.below(3) {
        if r.one_in(3) {
            let b = if r.one_in(mistakes) || fitting.is_empty() { &r.pick(&m.bundles).0 } else { *r.pick(&fitting) };
            if !fitting.is_empty() || r.one_in(mistakes) { writeln!(out, "{who}.bundles {b}{}", if r.one_in(3) { format!(" {b}") } else { String::new() }).unwrap(); }
        } else { draws(r, out, m, who, t, false, mistakes); }
    }
    if grouped { writeln!(out, "{who}.pop").unwrap(); }
    if has_occlusion { writeln!(out, "{who}.endocclusion").unwrap(); }
    if !r.one_in(mistakes * 4) { writeln!(out, "{who}.end").unwrap(); }
}

pub fn file(r: &mut Rng) -> String {
    let flags = *r.pick(&["", "VALIDATION_INDIRECT_CALL", "VALIDATION_INDIRECT_CALL", "STRICT_WEBGPU_COMPLIANCE", "DISCARD_HAL_LABELS|VALIDATION_INDIRECT_CALL"]);
    let mut out = format!("instance flags={flags}\nadapter\n");
    let is_strict = flags.contains("STRICT");
    let features: Vec<&str> = FEATURES.iter().copied().filter(|f| !r.one_in(8) && !(is_strict && *f != "TIMESTAMP_QUERY")).collect();
    let mut m = Made { has_immediates: features.contains(&"IMMEDIATES"), has_multiview: features.contains(&"MULTIVIEW"), has_times: features.contains(&"TIMESTAMP_QUERY"), is_strict, bundles: vec![] };
    let mut limits = vec![];
    if m.has_immediates { limits.push("max_immediate_size:64"); }
    if m.has_multiview { limits.push("max_multiview_view_count:4"); }
    if r.one_in(12) { limits.push(r.pick(&["max_bind_groups_plus_vertex_buffers:4", "max_color_attachments:2", "max_color_attachment_bytes_per_sample:12"])); }
    writeln!(out, "device d features={} limits={}", features.join("|"), limits.join(",")).unwrap();
    out += "\
texture ta size=4x4x1 usage=RENDER_ATTACHMENT|TEXTURE_BINDING|COPY_DST|COPY_SRC
view a ta label=a
texture tb size=4x4x1 usage=RENDER_ATTACHMENT|TEXTURE_BINDING
view b tb label=b
texture tm size=4x4x1 samples=4 usage=RENDER_ATTACHMENT
view m tm label=m
texture tzs size=4x4x1 format=depth24plus-stencil8 usage=RENDER_ATTACHMENT|TEXTURE_BINDING
view zs tzs label=zs
texture tz size=4x4x1 format=depth32float usage=RENDER_ATTACHMENT
view z tz label=z
texture ts8 size=4x4x1 format=stencil8 usage=RENDER_ATTACHMENT
view s8 ts8 label=s8
texture th size=4x4x1 format=rgba16float usage=RENDER_ATTACHMENT
view h th label=h
texture tr8 size=4x4x1 format=r8unorm usage=RENDER_ATTACHMENT
view r tr8 label=r
texture t3 size=4x4x4 dim=D3 format=rgba16float usage=RENDER_ATTACHMENT
view v3 t3 label=v3
texture tl size=4x4x2 usage=RENDER_ATTACHMENT|TEXTURE_BINDING
view l2 tl dim=D2Array label=l2
texture ts2 size=8x8x1 usage=RENDER_ATTACHMENT|COPY_SRC
view s2 ts2 label=s2
texture tmip size=8x8x1 mips=2 usage=RENDER_ATTACHMENT
view mip tmip mips=1+1 label=mip
texture tnr size=4x4x1 usage=TEXTURE_BINDING
view nr tnr label=nr
texture tgone size=4x4x1 usage=RENDER_ATTACHMENT label=tgone
view gone tgone label=gone
texture ttr size=4x4x1 usage=RENDER_ATTACHMENT|TRANSIENT_ATTACHMENT
view tr ttr label=tr
texture tztr size=4x4x1 format=depth32float usage=RENDER_ATTACHMENT|TRANSIENT_ATTACHMENT
view ztr tztr label=ztr
buffer vb size=256 usage=VERTEX|COPY_DST|STORAGE label=vb
buffer vs size=32 usage=VERTEX|INDEX label=vs
buffer ib size=48 usage=INDEX label=ib
buffer ia size=96 usage=INDIRECT|STORAGE label=ia
buffer ib2 size=256 usage=INDIRECT|COPY_DST label=ib2
buffer ub size=768 usage=UNIFORM label=ub
buffer sb size=64 usage=STORAGE label=sb
buffer wb size=64 usage=STORAGE|VERTEX label=wb
buffer small size=16 usage=STORAGE label=small
buffer gonebuffer size=64 usage=VERTEX label=gonebuffer
queryset qt type=timestamp count=8 label=qt
queryset qo type=occlusion count=4 label=qo
queryset qs type=VERTEX_SHADER_INVOCATIONS count=4 label=qs
queryset goneset type=occlusion count=4 label=goneset
layout l0 0:VERTEX|FRAGMENT:uniform:dynamic label=l0
layout l1 0:VERTEX|FRAGMENT:readonly 1:FRAGMENT:texture:unfilterable 2:FRAGMENT:storage label=l1
layout lw 0:VERTEX:readonly label=lw
pipelinelayout pl0
pipelinelayout pl1 l0
pipelinelayout pl2 - l1
";
    out += SHADERS;
    if m.has_immediates { out += "pipelinelayout pl3 immediates=32\n"; out += IMMEDIATES; }
    let shown = *r.pick(&["nr", "b", "b", "nr"]);
    writeln!(out, "group g0 l0 0:ub@0+16 label=g0\ngroup g1 l1 0:sb 1:{shown} 2:wb label=g1\ngroup g1small l1 0:small 1:nr 2:wb label=g1small\ngroup gw lw 0:vb label=gw\ngroup gone lw 0:vb label=gone").unwrap();
    pipelines(&mut out, &m);
    out += "render gonepipeline vmodule=sh ventry=va fmodule=sh fentry=fa targets=rgba8unorm\n";
    for (i, t) in TARGETS.iter().enumerate() {
        if t.views > 0 && !m.has_multiview { continue; }
        // The fragment stage is not there for every target, so neither are all the bindings.
        writeln!(out, "getlayout dl{i}10 p{i}1d 0\ngroup d{i}10 dl{i}10 0:ub@0+16").unwrap();
        writeln!(out, "getlayout dl{i}21 p{i}2d 1\ngroup d{i}21 dl{i}21 0:sb{}", if t.formats.is_empty() { "" } else { " 1:nr 2:wb" }).unwrap();
    }
    let mistakes = *r.pick(&[12, 30, 60, 200]);
    for i in 0..6 {
        // A bundle may be made of what is gone, which is only told when it runs.
        if r.one_in(20) { writeln!(out, "{}", r.pick(&["destroy wb", "destroy ub", "destroy vb", "destroy ia", "destroy gonebuffer"])).unwrap(); }
        let mut t = r.below(TARGETS.len() as u64) as usize;
        if TARGETS[t].views > 0 && !m.has_multiview { t = 0; }
        let target = &TARGETS[t];
        let mut line = format!("bundle x{i} label=x{i} samples={}", target.samples);
        if !target.formats.is_empty() { write!(line, " colors={}", if r.one_in(mistakes) { *r.pick(&["rgba8unorm,-", "depth32float", "rgb9e5ufloat", "bc1-rgba-unorm", "-", "-,-,-,-,-,-,-,-,-"]) } else { target.formats }).unwrap(); }
        if let Some((_, format)) = target.depth { write!(line, " depth={format}/{}/{}", r.pick(&["rw", "rw", "ro"]), r.pick(&["rw", "rw", "ro"])).unwrap(); }
        if target.views > 0 { write!(line, " multiview={}", target.views).unwrap(); }
        writeln!(out, "{line}").unwrap();
        let grouped = r.one_in(4);
        if grouped { writeln!(out, "x{i}.push in{i}").unwrap(); }
        draws(r, &mut out, &m, &format!("x{i}"), t, true, mistakes);
        if grouped { writeln!(out, "x{i}.pop").unwrap(); }
        writeln!(out, "x{i}.finish y{i}{}", if r.one_in(2) { format!(" label=Y{i}") } else { String::new() }).unwrap();
        m.bundles.push((format!("y{i}"), t));
    }
    out += "bundle x9 colors=rgba8unorm\nx9.finish gonebundle label=gonebundle\n";
    // Some things are gone before anybody uses them, or while.
    let gone = ["destroy tgone", "destroy gonebuffer", "destroy goneset", "drop y0", "destroy wb", "destroy ub"];
    if r.one_in(3) { writeln!(out, "{}", r.pick(&gone)).unwrap(); }
    for e in 0..4 {
        writeln!(out, "encoder e{e} label=e{e}").unwrap();
        for k in 0..1 + r.below(3) {
            if r.one_in(4) { let timestamp = if m.has_times && r.one_in(4) { "timestamp qt 7" } else { "marker x" }; writeln!(out, "e{e}.{}", r.pick(&["clearb vb 0", "copytt from=ta to=tb size=4x4x1", "push outer", "marker between", timestamp, "resolve qo 0 4 ib2 0", "clearb ib2 0+16"])).unwrap(); }
            pass(r, &mut out, &m, &format!("e{e}"), &format!("r{e}{k}"), mistakes);
        }
        if out.contains(&format!("e{e}.push outer")) { writeln!(out, "e{e}.pop").unwrap(); }
        if r.one_in(12) { writeln!(out, "{}", r.pick(&gone)).unwrap(); }
        writeln!(out, "finish e{e} c{e} label=c{e}").unwrap();
        if r.one_in(12) { writeln!(out, "{}", r.pick(&gone)).unwrap(); }
        if !r.one_in(5) { writeln!(out, "submit c{e}").unwrap(); }
        if r.one_in(3) { writeln!(out, "poll wait").unwrap(); }
    }
    out
}
