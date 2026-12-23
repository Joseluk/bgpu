//! Makes files of calls that only make resources, from descriptors that are random but often right.
use crate::make_core::{lesser_adapter, Rng};
use std::fmt::Write as _;
use std::path::Path;

const FORMATS: &[&str] = &[
    "r8unorm", "r8snorm", "r8uint", "r8sint", "r16uint", "r16sint", "r16unorm", "r16snorm", "r16float", "rg8unorm", "rg8snorm", "rg8uint", "rg8sint", "r32uint", "r32sint", "r32float", "rg16uint", "rg16sint",
    "rg16unorm", "rg16snorm", "rg16float", "rgba8unorm", "rgba8unorm-srgb", "rgba8snorm", "rgba8uint", "rgba8sint", "bgra8unorm", "bgra8unorm-srgb", "rgb9e5ufloat", "rgb10a2uint", "rgb10a2unorm",
    "rg11b10ufloat", "r64uint", "rg32uint", "rg32sint", "rg32float", "rgba16uint", "rgba16sint", "rgba16unorm", "rgba16snorm", "rgba16float", "rgba32uint", "rgba32sint", "rgba32float", "stencil8",
    "depth16unorm", "depth24plus", "depth24plus-stencil8", "depth32float", "depth32float-stencil8", "nv12", "p010", "bc1-rgba-unorm", "bc3-rgba-unorm-srgb", "bc4-r-snorm", "bc6h-rgb-float", "bc7-rgba-unorm",
    "etc2-rgb8unorm", "eac-rg11snorm", "astc-4x4-unorm", "astc-8x5-unorm-srgb", "astc-12x12-unorm",
];
const SIZES: &[u32] = &[1, 2, 4, 4, 8, 8, 16, 24, 60, 5, 0, 8192, 8193];
const TEXTURE_USAGES: &[&str] = &["COPY_SRC", "COPY_DST", "TEXTURE_BINDING", "TEXTURE_BINDING", "STORAGE_BINDING", "RENDER_ATTACHMENT", "RENDER_ATTACHMENT", "TRANSIENT_ATTACHMENT", "STORAGE_ATOMIC"];
const VIEW_DIMENSIONS: &[&str] = &["D1", "D2", "D2Array", "Cube", "CubeArray", "D3"];
const ASPECTS: &[&str] = &["All", "DepthOnly", "StencilOnly", "Plane0", "Plane1", "Plane2"];

fn some<'a>(r: &mut Rng, all: &[&'a str], most: usize) -> Vec<&'a str> {
    let mut out: Vec<&str> = (0..1 + r.below(most)).map(|_| *r.pick(all)).collect();
    out.sort();
    out.dedup();
    out
}

/// A format of the same size, or any.
fn near<'a>(r: &mut Rng, f: &'a str) -> &'a str {
    if r.one_in(2) { return f; }
    if let Some(plain) = f.strip_suffix("-srgb") { return plain; }
    r.pick(FORMATS)
}

fn texture(r: &mut Rng, name: &str) -> (String, &'static str, u32, u32) {
    let format = *r.pick(FORMATS);
    let dim = *r.pick(&["D2", "D2", "D2", "D2", "D1", "D3"]);
    let w = *r.pick(SIZES);
    let h = if dim == "D1" && !r.one_in(5) { 1 } else if r.one_in(2) { w } else { *r.pick(SIZES) };
    let d = if dim == "D1" && !r.one_in(5) { 1 } else { *r.pick(&[1, 1, 1, 2, 6, 6, 12, 7, 0, 257, 2049]) };
    let mips = *r.pick(&[1, 1, 1, 2, 3, 0, 5, 20]);
    let samples = *r.pick(&[1, 1, 1, 1, 1, 4, 4, 2, 3, 8, 0]);
    let mut l = format!("texture {name} format={format} size={w}x{h}x{d} mips={mips} samples={samples} dim={dim} usage={} label={name}", if r.one_in(30) { String::new() } else { some(r, TEXTURE_USAGES, 3).join("|") });
    if r.one_in(5) { let n: Vec<&str> = (0..1 + r.below(2)).map(|_| near(r, format)).collect(); write!(l, " views={}", n.join(",")).unwrap(); }
    if r.one_in(4) { write!(l, " binding={}", r.pick(VIEW_DIMENSIONS)).unwrap(); }
    (l, format, d, mips)
}

fn view(r: &mut Rng, name: &str, texture: &str, format: &str, layers: u32, mips: u32) -> String {
    let mut l = format!("view {name} {texture} label={name}");
    if r.one_in(4) { write!(l, " format={}", near(r, format)).unwrap(); }
    if r.one_in(2) { write!(l, " dim={}", r.pick(VIEW_DIMENSIONS)).unwrap(); }
    if r.one_in(3) { write!(l, " aspect={}", r.pick(ASPECTS)).unwrap(); }
    if r.one_in(3) { write!(l, " usage={}", some(r, TEXTURE_USAGES, 2).join("|")).unwrap(); }
    if r.one_in(2) { let at = r.below(mips as usize + 1); write!(l, " mips={at}+{}", *r.pick(&[1, 1, 1, 2, 0])).unwrap(); }
    if r.one_in(2) { let at = r.below((layers as usize).min(14) + 1); write!(l, " layers={at}+{}", *r.pick(&[1, 1, 6, 6, 12, 2, 0])).unwrap(); }
    if r.one_in(8) { write!(l, " swizzle={}", r.pick(&["rgba", "bgra", "r001"])).unwrap(); }
    l
}

fn entry(r: &mut Rng, binding: usize) -> String {
    let stages = if r.one_in(3) { some(r, &["VERTEX", "FRAGMENT", "COMPUTE"], 3).join("|") } else { "COMPUTE".into() };
    let image = |r: &mut Rng, dim: &str| format!("image:{}:{}{dim}", r.pick(&["write", "write", "read", "readwrite", "atomic"]), r.pick(&["rgba8unorm", "rgba8unorm", "r32uint", "r32float", "rgba16float", "bgra8unorm", "rg8unorm"]));
    let dim = if r.one_in(3) { format!(":{}", r.pick(VIEW_DIMENSIONS)) } else { String::new() };
    let ty = match r.below(9) {
        0 | 1 => format!("{}{}{}", r.pick(&["uniform", "storage", "readonly"]), r.pick(&["", "", ":dynamic"]), r.pick(&["", ":min16", ":min256"])),
        2 => format!("sampler{}", r.pick(&["", ":nonfiltering", ":comparison"])),
        3..=5 => format!("texture:{}{dim}{}", r.pick(&["float", "float", "unfilterable", "depth", "sint", "uint"]), r.pick(&["", "", "", ":ms"])),
        6 | 7 => image(r, &dim),
        _ => "external".into(),
    };
    let count = if r.one_in(8) { format!("*{}", r.pick(&[1, 2, 3])) } else { String::new() };
    format!("{binding}:{stages}:{ty}{count}")
}

fn script(r: &mut Rng) -> Vec<String> {
    let features = *r.pick(&["", "ALL|-TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES", "ALL|-TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES", "TEXTURE_COMPRESSION_BC|TEXTURE_FORMAT_NV12|TEXTURE_FORMAT_16BIT_NORM", "TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES|TEXTURE_ATOMIC|FLOAT32_FILTERABLE", "MULTISAMPLE_ARRAY|MULTIVIEW|TEXTURE_COMPONENT_SWIZZLE",
        "TEXTURE_BINDING_ARRAY|BUFFER_BINDING_ARRAY|STORAGE_RESOURCE_BINDING_ARRAY|EXTERNAL_TEXTURE"]);
    let experimental = if features.starts_with("ALL") { " experimental" } else { "" };
    let base = *r.pick(&["", "", " base=downlevel", " base=webgl2", " base=adapter"]);
    let mut out: Vec<String> = vec!["instance".into(), lesser_adapter(r), format!("device d label=dev queue=q features={features}{base}{experimental}")];
    let mut views: Vec<String> = vec![];
    for n in 0..12 {
        let name = format!("t{n}");
        let (l, format, layers, mips) = texture(r, &name);
        out.push(l);
        for k in 0..1 + r.below(4) {
            let v = format!("v{n}x{k}");
            out.push(view(r, &v, &name, format, layers, mips));
            views.push(v);
        }
    }
    for n in 0..4 {
        out.push(format!("buffer b{n} usage={} size={} label=b{n}", r.pick(&["UNIFORM", "STORAGE", "UNIFORM|STORAGE", "UNIFORM|STORAGE|COPY_DST", "COPY_DST"]), r.pick(&[0, 16, 64, 256, 1024, 1026, 100_000])));
        let ends = *r.pick(&["", "", " lodmin=2 lodmax=1", " lodmin=-1", " aniso=4", " aniso=0", " min=Linear mag=Linear mip=Linear aniso=16", " border=Zero", " address=ClampToBorder,Repeat,Repeat", " compare=Less"]);
        out.push(format!("sampler s{n} label=s{n}{ends} {}", r.pick(&["", "min=Linear", "mag=Linear"])));
        out.push(format!("queryset q{n} type={} count={} label=q{n}", r.pick(&["occlusion", "timestamp", "CLIPPER_INVOCATIONS"]), r.pick(&[0, 1, 4096, 4097])));
    }
    let resource = |r: &mut Rng, e: &str| -> String {
        let one = |r: &mut Rng| {
            // Often what the layout wants.
            if !r.one_in(12) {
                if e.contains(":uniform") || e.contains(":storage") || e.contains(":readonly") { return format!("b{}{}", r.below(4), r.pick(&["", "", "@256+16", "@0+16", "@0+256", "@4", "@256", "@0+0", "@0+18"])); }
                if e.contains(":sampler") { return format!("s{}", r.below(4)); }
            }
            r.pick(&views).clone()
        };
        let many = if e.contains('*') != r.one_in(12) { Some(r.below(4)) } else { None };
        match many { Some(0) => "[]".into(), Some(n) => { let first = one(r); let kind = &first[..1]; format!("[{}]", (0..n).map(|_| if kind == "v" { r.pick(&views).clone() } else { first.clone() }).collect::<Vec<_>>().join(";")) } None => one(r) }
    };
    for n in 0..10 {
        let count = 1 + r.below(4);
        let entries: Vec<String> = (0..count).map(|i| { let b = if r.one_in(20) { 1000 } else if r.one_in(20) { 0 } else { i }; entry(r, b) }).collect();
        out.push(format!("layout l{n} {} label=l{n}", entries.join(" ")));
        out.push(format!("pipelinelayout y{n} {} label=y{n}{}", (0..1 + r.below(5)).map(|_| if r.one_in(5) { "-".into() } else { format!("l{}", r.below(n + 1)) }).collect::<Vec<_>>().join(" "), r.pick(&["", "", " immediates=4", " immediates=6", " immediates=1000"])));
        for k in 0..3 {
            let mut all: Vec<String> = entries.iter().enumerate().map(|(i, e)| format!("{}:{}", if r.one_in(25) { r.below(6) } else { e.split(':').next().unwrap().parse().unwrap_or(i) }, resource(r, e))).collect();
            if r.one_in(20) { all.pop(); }
            out.push(format!("group g{n}x{k} l{n} {} label=g{n}x{k}", all.join(" ")));
        }
    }
    for n in 0..4 {
        let planes: Vec<String> = (0..1 + r.below(3)).map(|_| r.pick(&views).clone()).collect();
        out.push(format!("external x{n} format={} planes={} label=x{n}", r.pick(&["Rgba", "Rgba", "Nv12", "Yu12"]), planes.join(",")));
    }
    for _ in 0..6 {
        let all = [r.pick(&views).clone(), format!("t{}", r.below(12)), format!("b{}", r.below(4)), format!("l{}", r.below(10))];
        let how = *r.pick(&["drop", "destroy"]);
        out.push(format!("{how} {}", r.pick(&all)));
    }
    out.push("poll wait".into());
    out
}

pub fn all(to: &Path, seed: u64, files: usize) {
    std::fs::create_dir_all(to).unwrap();
    for n in 0..files {
        let mut r = Rng::new(seed, n);
        std::fs::write(to.join(format!("{seed}r{n:05}.calls")), script(&mut r).join("\n") + "\n").unwrap();
    }
}
