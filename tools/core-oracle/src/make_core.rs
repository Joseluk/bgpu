//! Makes files of calls: scripts that mostly do what is allowed, with one or two things then changed at random. What is
//! right is for wgpu to say, so nothing here knows whether a file still is.
use std::fmt::Write as _;
use std::path::Path;
use wgpu_types as wgt;

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64, n: usize) -> Self {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(n as u64 * 0xD1B5_4A32_D192_ED03) | 1);
        for _ in 0..8 { r.below(2); }
        r
    }
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % n
    }
    pub fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
    pub fn pick<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.below(all.len())]
    }
}

const BUFFER_USAGES: &[&str] = &[
    "COPY_SRC|COPY_DST", "STORAGE|COPY_SRC|COPY_DST", "UNIFORM|COPY_DST", "STORAGE|UNIFORM|COPY_SRC|COPY_DST", "MAP_READ|COPY_DST", "MAP_WRITE|COPY_SRC", "INDIRECT|STORAGE|COPY_DST",
    "QUERY_RESOLVE|COPY_SRC", "VERTEX|COPY_DST", "INDEX|COPY_SRC|COPY_DST",
];
const FORMATS: &[&str] = &[
    "rgba8unorm", "rgba8unorm-srgb", "bgra8unorm", "r8unorm", "r8uint", "rg16float", "rgba32float", "r32float", "r32uint", "depth32float", "depth24plus", "depth16unorm", "stencil8", "depth24plus-stencil8",
    "bc1-rgba-unorm", "bc7-rgba-unorm", "etc2-rgb8unorm", "astc-6x5-unorm", "rgb9e5ufloat", "rgba16snorm", "nv12",
];
const FEATURES: &[&str] = &[
    "", "TIMESTAMP_QUERY|TIMESTAMP_QUERY_INSIDE_ENCODERS|TIMESTAMP_QUERY_INSIDE_PASSES|PIPELINE_STATISTICS_QUERY|CLEAR_TEXTURE", "TEXTURE_COMPRESSION_BC|TEXTURE_COMPRESSION_ASTC|TEXTURE_COMPRESSION_ETC2|CLEAR_TEXTURE",
    "TEXTURE_FORMAT_NV12|EXTERNAL_TEXTURE|CLEAR_TEXTURE", "MAPPABLE_PRIMARY_BUFFERS|TIMESTAMP_QUERY", "IMMEDIATES|TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES|FLOAT32_FILTERABLE",
    "TEXTURE_BINDING_ARRAY|BUFFER_BINDING_ARRAY|STORAGE_RESOURCE_BINDING_ARRAY|PARTIALLY_BOUND_BINDING_ARRAY", "ALL|-TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES",
];

struct Buf {
    name: String,
    size: u64,
    usage: &'static str,
}
struct Tex {
    name: String,
    format: wgt::TextureFormat,
    size: [u32; 3],
    is_3d: bool,
    mips: u32,
    samples: u32,
    usage: String,
}

#[derive(Default)]
struct World {
    lines: Vec<String>,
    counts: usize,
    buffers: Vec<Buf>,
    textures: Vec<Tex>,
    views: Vec<String>,
    query_sets: Vec<(String, u32, bool)>,
    has_compute: bool,
    commands: Vec<String>,
    features: &'static str,
}

fn format_of(s: &str) -> wgt::TextureFormat {
    crate::args::format(s)
}

impl World {
    fn name(&mut self, kind: &str) -> String {
        self.counts += 1;
        format!("{kind}{}", self.counts)
    }
    fn say(&mut self, line: String) {
        self.lines.push(line);
    }
    fn with(&self, r: &mut Rng, usage: &str) -> Option<(String, u64)> {
        let all: Vec<_> = self.buffers.iter().filter(|b| b.usage.split('|').any(|u| u == usage)).collect();
        if all.is_empty() { None } else { let b = r.pick(&all); Some((b.name.clone(), b.size)) }
    }

    fn buffer(&mut self, r: &mut Rng) {
        let usage = *r.pick(BUFFER_USAGES);
        let size = *r.pick(&[16u64, 64, 256, 1024, 4096, 18, 0, 65536]);
        let name = self.name("b");
        let mapped = if r.one_in(6) && size.is_multiple_of(4) { " mapped" } else { "" };
        self.say(format!("buffer {name} usage={usage} size={size}{mapped} label={name}"));
        if !mapped.is_empty() {
            if r.one_in(2) { self.say(format!("fill {name} 0 7")); }
            self.say(format!("unmap {name}"));
        }
        self.buffers.push(Buf { name, size, usage });
    }

    fn texture(&mut self, r: &mut Rng) {
        let f = *r.pick(FORMATS);
        let format = format_of(f);
        let (bw, bh) = format.block_dimensions();
        let is_plain = (bw, bh) == (1, 1) && !format.is_depth_stencil_format() && format.planes().is_none();
        let is_3d = is_plain && r.one_in(5);
        let samples = if format == wgt::TextureFormat::Rgba8Unorm && !is_3d && r.one_in(4) { 4 } else { 1 };
        let step = if format.planes().is_some() { (2, 2) } else { (bw, bh) };
        let w = step.0 * (4 << r.below(3)) as u32;
        let h = step.1 * (4 << r.below(3)) as u32;
        let depth = if samples > 1 { 1 } else { 1 + r.below(4) as u32 };
        let mips = if samples > 1 || format.planes().is_some() { 1 } else { 1 + r.below(2) as u32 };
        let mut usage = String::from(*r.pick(&["COPY_SRC|COPY_DST", "COPY_SRC|COPY_DST|TEXTURE_BINDING", "TEXTURE_BINDING", "COPY_DST|TEXTURE_BINDING"]));
        if samples > 1 || (r.one_in(3) && (is_plain || format.is_depth_stencil_format()) && !is_3d && f != "rgb9e5ufloat") { usage += "|RENDER_ATTACHMENT"; }
        if f == "rgba8unorm" && samples == 1 && r.one_in(2) { usage += "|STORAGE_BINDING"; }
        let name = self.name("t");
        let dim = if is_3d { " dim=D3" } else { "" };
        self.say(format!("texture {name} format={f} size={w}x{h}x{depth} mips={mips} samples={samples} usage={usage}{dim} label={name}"));
        self.textures.push(Tex { name, format, size: [w, h, depth], is_3d, mips, samples, usage });
    }

    fn view(&mut self, r: &mut Rng) {
        if self.textures.is_empty() { return; }
        let i = r.below(self.textures.len());
        let t = &self.textures[i];
        let (texture, mips, layers) = (t.name.clone(), t.mips, if t.is_3d { 1 } else { t.size[2] });
        let mut line = String::new();
        if r.one_in(2) { write!(line, " mips={}+1", r.below(mips as usize)).unwrap(); }
        if r.one_in(3) { write!(line, " layers={}+1 dim=D2", r.below(layers as usize)).unwrap(); }
        if t.format.is_combined_depth_stencil_format() && !r.one_in(4) { line += *r.pick(&[" aspect=DepthOnly", " aspect=StencilOnly"]); }
        if t.format.planes().is_some() { line += *r.pick(&[" aspect=Plane0", " aspect=Plane1", ""]); }
        let name = self.name("v");
        self.say(format!("view {name} {texture}{line} label={name}"));
        self.views.push(name);
    }

    /// A place in a texture and a size that fits there, as the words of a copy.
    fn place(&self, r: &mut Rng, t: &Tex, key: &str, within: Option<[u32; 3]>) -> (String, [u32; 3], &'static str) {
        let mip = r.below(t.mips as usize) as u32;
        let (bw, bh) = if t.format.planes().is_some() { (2, 2) } else { t.format.block_dimensions() };
        let blocks = |n: u32, b: u32| (n >> mip).max(1).div_ceil(b);
        let (mut w, mut h) = (blocks(t.size[0], bw), blocks(t.size[1], bh));
        let deep = if t.is_3d { (t.size[2] >> mip).max(1) } else { t.size[2] };
        if let Some(m) = within { w = w.min(m[0] / bw).max(1); h = h.min(m[1] / bh).max(1); }
        let whole = t.format.is_depth_stencil_format() || t.samples > 1;
        let aspect = if t.format.is_combined_depth_stencil_format() && within.is_none() { *r.pick(&["StencilOnly", "All"]) } else if t.format.planes().is_some() && within.is_none() { "Plane0" } else { "All" };
        let (sw, sh, x, y) = if whole { (w, h, 0, 0) } else {
            let (sw, sh) = (1 + r.below(w as usize) as u32, 1 + r.below(h as usize) as u32);
            (sw, sh, r.below((w - sw + 1) as usize) as u32, r.below((h - sh + 1) as usize) as u32)
        };
        let d = 1 + r.below(deep as usize) as u32;
        let z = r.below((deep - d + 1) as usize) as u32;
        let mut s = format!("{key}={} {key}mip={mip} {key}at={}x{}x{z}", t.name, x * bw, y * bh);
        if aspect != "All" { write!(s, " {key}aspect={aspect}").unwrap(); }
        (s, [sw * bw, sh * bh, d], aspect)
    }

    fn copyable(&self, r: &mut Rng, usage: &str) -> Option<usize> {
        let all: Vec<usize> = (0..self.textures.len()).filter(|&i| self.textures[i].usage.contains(usage)).collect();
        if all.is_empty() { None } else { Some(*r.pick(&all)) }
    }

    /// row, rows and the bytes that a copy of that size takes.
    fn linear(r: &mut Rng, t: &Tex, size: [u32; 3], aspect: &str, align: u32) -> (u32, u32, u64, u32) {
        let (bw, bh) = t.format.block_dimensions();
        let a = match aspect { "StencilOnly" => wgt::TextureAspect::StencilOnly, "Plane0" => wgt::TextureAspect::Plane0, _ => wgt::TextureAspect::All };
        let block = t.format.block_copy_size(Some(a)).unwrap_or(4);
        let dense = size[0].div_ceil(bw) * block;
        let row = dense.next_multiple_of(align) + align * r.below(2) as u32;
        let high = size[1].div_ceil(bh);
        let rows = high + r.below(2) as u32;
        let bytes = u64::from(row) * u64::from(rows) * u64::from(size[2] - 1) + u64::from(row) * u64::from(high - 1) + u64::from(dense);
        (row, rows, bytes, block.max(4))
    }

    fn copies(&mut self, r: &mut Rng, e: &str) {
        match r.below(9) {
            0 | 1 => {
                if let (Some((a, n)), Some((b, m))) = (self.with(r, "COPY_SRC"), self.with(r, "COPY_DST")) {
                    let size = n.min(m) / 4 * 4;
                    let part = size / 4 * r.below(5) as u64 / 4 * 4;
                    self.say(format!("{e}.copybb {a} {} {b} {} {part}", (n - part) / 8 * 4, (m - part) / 8 * 4));
                }
            }
            2 => if let Some((b, n)) = self.with(r, "COPY_DST") {
                let at = n / 8 * 4;
                self.say(if r.one_in(2) { format!("{e}.clearb {b} {at}+{}", (n - at) / 4 * 4) } else { format!("{e}.clearb {b} 0+{}", n / 4 * 4) });
            },
            3 | 4 => if let Some(i) = self.copyable(r, "COPY_DST") {
                let t = &self.textures[i];
                let (place, size, aspect) = self.place(r, t, "to", None);
                let (row, rows, bytes, block) = Self::linear(r, t, size, aspect, 256);
                self.with_room(r, "COPY_SRC", bytes, |w, b, off| w.say(format!("{e}.copybt from={b} {place} size={}x{}x{} row={row} rows={rows} offset={}", size[0], size[1], size[2], off / u64::from(block) * u64::from(block))));
            },
            5 => if let Some(i) = self.copyable(r, "COPY_SRC") {
                let t = &self.textures[i];
                let (place, size, aspect) = self.place(r, t, "from", None);
                let (row, rows, bytes, block) = Self::linear(r, t, size, aspect, 256);
                self.with_room(r, "COPY_DST", bytes, |w, b, off| w.say(format!("{e}.copytb {place} to={b} size={}x{}x{} row={row} rows={rows} offset={}", size[0], size[1], size[2], off / u64::from(block) * u64::from(block))));
            },
            6 | 7 => if let Some(i) = self.copyable(r, "COPY_SRC") {
                let same: Vec<usize> = (0..self.textures.len()).filter(|&j| j != i && self.textures[j].usage.contains("COPY_DST") && self.textures[j].samples == self.textures[i].samples && self.textures[j].format.remove_srgb_suffix() == self.textures[i].format.remove_srgb_suffix()).collect();
                if same.is_empty() { return; }
                let j = *r.pick(&same);
                let (from, size, _) = self.place(r, &self.textures[i], "from", Some(self.textures[j].size));
                let (to, other, _) = self.place(r, &self.textures[j], "to", Some(size));
                let size = [size[0].min(other[0]), size[1].min(other[1]), size[2].min(other[2])];
                self.say(format!("{e}.copytt {from} {to} size={}x{}x{}", size[0], size[1], size[2]));
            },
            _ => if self.features.contains("CLEAR_TEXTURE") && !self.textures.is_empty() {
                let i = r.below(self.textures.len());
                let (n, m) = (self.textures[i].name.clone(), r.below(self.textures[i].mips as usize));
                self.say(format!("{e}.cleart {n} mips={m}"));
            },
        }
    }

    fn with_room(&mut self, r: &mut Rng, usage: &str, bytes: u64, f: impl FnOnce(&mut Self, &str, u64)) {
        let all: Vec<usize> = (0..self.buffers.len()).filter(|&i| self.buffers[i].usage.contains(usage) && self.buffers[i].size >= bytes).collect();
        let (name, room) = if all.is_empty() {
            let name = self.name("b");
            let size = bytes.next_multiple_of(256) + 256 * r.below(3) as u64;
            self.say(format!("buffer {name} usage=COPY_SRC|COPY_DST size={size} label={name}"));
            self.buffers.push(Buf { name: name.clone(), size, usage: "COPY_SRC|COPY_DST" });
            (name, size - bytes)
        } else {
            let b = &self.buffers[*r.pick(&all)];
            (b.name.clone(), b.size - bytes)
        };
        let offset = if r.one_in(2) { 0 } else { room.min(256) };
        f(self, &name, offset);
    }

    /// The shaders and layouts that every compute pass uses.
    fn compute_setup(&mut self) {
        self.has_compute = true;
        for l in [
            "shader sh label=sh <<",
            "@group(0) @binding(0) var<storage, read_write> a: array<u32>;\n@group(0) @binding(1) var<uniform> u: vec4<u32>;\n@group(1) @binding(0) var<storage, read> r: array<u32>;\n@group(1) @binding(1) var t: texture_2d<f32>;\n@compute @workgroup_size(1) fn one() { a[0] = u.x; }\n@compute @workgroup_size(1) fn two() { a[0] = r[0] + u32(textureLoad(t, vec2<i32>(0), 0).x); }\n.",
            "layout la 0:COMPUTE:storage 1:COMPUTE:uniform label=la",
            "layout lb 0:COMPUTE:readonly 1:COMPUTE:texture:float label=lb",
            "layout ld 0:COMPUTE:storage:dynamic 1:COMPUTE:uniform:dynamic:min16 label=ld",
            "layout li 0:COMPUTE:image:write:rgba8unorm 1:COMPUTE:sampler:nonfiltering label=li",
            "pipelinelayout ya la label=ya",
            "pipelinelayout yb la lb label=yb",
            "pipelinelayout yd ld label=yd",
            "compute p1 module=sh entry=one layout=ya label=p1",
            "compute p2 module=sh entry=two layout=yb label=p2",
            "compute p3 module=sh entry=one layout=yd label=p3",
            "compute p4 module=sh entry=one label=p4",
            "buffer st usage=STORAGE|COPY_SRC|COPY_DST size=1024 label=st",
            "buffer sr usage=STORAGE|COPY_DST size=512 label=sr",
            "buffer un usage=UNIFORM|COPY_DST size=1024 label=un",
            "buffer in usage=INDIRECT|COPY_DST|STORAGE size=1024 label=in",
            "texture tx usage=TEXTURE_BINDING|COPY_DST|STORAGE_BINDING size=4x4 label=tx",
            "view vx tx label=vx",
            "sampler sa label=sa",
            "group ga la 0:st 1:un label=ga",
            "group gb lb 0:sr 1:vx label=gb",
            "group gd ld 0:st@0+256 1:un@256+16 label=gd",
            "group gi li 0:vx 1:sa label=gi",
            "group gj la 0:in 1:un@256 label=gj",
        ] { self.say(l.into()); }
    }

    fn compute(&mut self, r: &mut Rng, e: &str) {
        if !self.has_compute { self.compute_setup(); }
        let p = self.name("c");
        let times = self.query_sets.iter().find(|q| q.2).cloned();
        let ts = match &times { Some((n, count, _)) if r.one_in(3) && *count > 1 => format!(" ts={n}:{}:{}", r.below(*count as usize - 1), count - 1), _ => String::new() };
        self.say(format!("{e}.compute {p} label={p}{ts}"));
        for _ in 0..1 + r.below(5) {
            match r.below(6) {
                0 => { self.say(format!("{p}.pipeline p1")); self.say(format!("{p}.group 0 {}", r.pick(&["ga", "gj"]))); }
                1 => { self.say(format!("{p}.pipeline p2")); self.say(format!("{p}.group 1 gb")); self.say(format!("{p}.group 0 {}", r.pick(&["ga", "gj"]))); }
                2 => { self.say(format!("{p}.pipeline p3")); self.say(format!("{p}.group 0 gd {} {}", 256 * r.below(4), 256 * r.below(3))); }
                3 => { self.say(format!("{p}.push x")); self.say(format!("{p}.marker y")); self.say(format!("{p}.pop")); continue; }
                4 => { self.say(format!("{p}.group 1 {}", r.pick(&["gb", "gi", "-"]))); continue; }
                _ => if let Some((n, count, _)) = &times { if self.features.contains("INSIDE_PASSES") { let line = format!("{p}.timestamp {n} {}", r.below(*count as usize)); self.say(line); } continue; } else { continue },
            }
            for _ in 0..1 + r.below(2) {
                self.say(if r.one_in(3) { format!("{p}.indirect in {}", 4 * r.below(200)) } else { format!("{p}.dispatch {} {} 1", r.below(9), 1 + r.below(3)) });
            }
        }
        self.say(format!("{p}.end"));
    }

    fn queries(&mut self, r: &mut Rng, e: &str) {
        let Some((n, count, is_time)) = (if self.query_sets.is_empty() { None } else { Some(r.pick(&self.query_sets).clone()) }) else { return };
        if is_time && self.features.contains("INSIDE_ENCODERS") {
            for _ in 0..r.below(4) { self.say(format!("{e}.timestamp {n} {}", r.below(count as usize))); }
        }
        let first = r.below(count as usize) as u32;
        let some = 1 + r.below((count - first) as usize) as u32;
        let all: Vec<_> = self.buffers.iter().filter(|b| b.usage.contains("QUERY_RESOLVE") && b.size >= u64::from(some) * 8).map(|b| b.name.clone()).collect();
        if let Some(b) = all.first() { self.say(format!("{e}.resolve {n} {first} {some} {b} 0")); }
    }

    fn encoder(&mut self, r: &mut Rng) {
        let e = self.name("e");
        self.say(format!("encoder {e} label={e}"));
        for _ in 0..1 + r.below(6) {
            match r.below(8) {
                0..=3 => self.copies(r, &e),
                4 | 5 => self.compute(r, &e),
                6 => self.queries(r, &e),
                _ => { self.say(format!("{e}.push g")); self.copies(r, &e); self.say(format!("{e}.pop")); }
            }
        }
        let k = self.name("k");
        self.say(format!("finish {e} {k}"));
        self.commands.push(k);
    }

    fn writes(&mut self, r: &mut Rng) {
        if r.one_in(2) {
            if let Some((b, n)) = self.with(r, "COPY_DST") {
                let part = n / 4 * r.below(5) as u64 / 4 * 4;
                self.say(format!("write {b} {} {part}", (n - part) / 8 * 4));
            }
        } else if let Some(i) = self.copyable(r, "COPY_DST") {
            let t = &self.textures[i];
            if t.samples > 1 { return; }
            let (place, size, aspect) = self.place(r, t, "to", None);
            let align = *r.pick(&[1, 4, 256]);
            let (row, rows, bytes, _) = Self::linear(r, t, size, aspect, align);
            self.say(format!("writetexture {place} size={}x{}x{} row={row} rows={rows} bytes={}", size[0], size[1], size[2], bytes + r.below(3) as u64));
        }
    }

    fn mapping(&mut self, r: &mut Rng) {
        let how = if r.one_in(2) { ("MAP_READ", "read") } else { ("MAP_WRITE", "write") };
        let Some((b, n)) = self.with(r, how.0) else { return };
        let at = n / 16 * 8;
        self.say(if r.one_in(2) { format!("map {b} {} 0", how.1) } else { format!("map {b} {} {at}+{}", how.1, (n - at) / 4 * 4) });
        self.say(format!("status {b}"));
        self.say("poll wait".into());
        self.say(format!("status {b}"));
        self.say(format!("range {b} {at}"));
        if how.1 == "write" { self.say(format!("fill {b} {at} 3")); } else { self.say(format!("read {b} {at}+8")); }
        self.say(format!("unmap {b}"));
    }

    fn submit(&mut self) {
        if self.commands.is_empty() { return; }
        let all = std::mem::take(&mut self.commands);
        self.say(format!("submit {}", all.join(" ")));
    }
}

/// One file in four has an adapter that can do less than all the back end says.
pub fn lesser_adapter(r: &mut Rng) -> String {
    let all = [
        "COMPUTE_SHADERS", "FRAGMENT_WRITABLE_STORAGE", "INDIRECT_EXECUTION", "CUBE_ARRAY_TEXTURES", "VERTEX_STORAGE", "ANISOTROPIC_FILTERING", "DEPTH_TEXTURE_AND_BUFFER_COPIES",
        "WEBGPU_TEXTURE_FORMAT_SUPPORT", "UNRESTRICTED_INDEX_BUFFER", "VIEW_FORMATS", "ARBITRARY_BINDING_VIEW_DIMENSIONS",
    ];
    if !r.one_in(4) { return "adapter".into(); }
    let some: Vec<&str> = all.into_iter().filter(|_| r.one_in(3)).collect();
    format!("adapter without={}", some.join("|"))
}

fn script(r: &mut Rng) -> Vec<String> {
    let mut w = World { features: r.pick(FEATURES), ..Default::default() };
    w.say(r.pick(&["instance", "instance", "instance", "instance flags=0x0"]).to_string());
    let adapter = lesser_adapter(r);
    w.say(adapter);
    let experimental = if w.features.starts_with("ALL") { " experimental" } else { "" };
    let limits = if w.features.contains("IMMEDIATES") { " limits=max_immediate_size:64" } else if w.features.contains("BINDING_ARRAY") { " limits=max_binding_array_elements_per_shader_stage:8" } else { "" };
    let base = *r.pick(&["", "", "", " base=downlevel", " base=webgl2"]);
    w.say(format!("device d label=dev queue=q features={}{limits}{base}{experimental}", w.features));
    for _ in 0..3 + r.below(5) { w.buffer(r); }
    for _ in 0..2 + r.below(5) { w.texture(r); }
    if w.features.contains("TIMESTAMP_QUERY") {
        let (n, count) = (w.name("q"), 1 + r.below(9) as u32);
        w.say(format!("queryset {n} type=timestamp count={count} label={n}"));
        w.query_sets.push((n, count, true));
    }
    let (n, count) = (w.name("q"), 1 + r.below(5) as u32);
    w.say(format!("queryset {n} count={count} label={n}"));
    w.query_sets.push((n, count, false));
    for _ in 0..6 + r.below(10) {
        match r.below(12) {
            0..=4 => w.encoder(r),
            5 | 6 => w.submit(),
            7 | 8 => w.writes(r),
            9 => w.mapping(r),
            10 => w.view(r),
            _ => { w.buffer(r); if r.one_in(2) { w.texture(r); } }
        }
    }
    w.submit();
    w.say("submitted".into());
    w.say("poll wait".into());
    w.lines
}

/// The words after a key that name something, and those that make things.
const MAKERS: &[&str] = &["buffer", "texture", "view", "sampler", "queryset", "layout", "pipelinelayout", "group", "compute", "encoder", "shader", "external"];

fn change_number(r: &mut Rng, n: u64) -> u64 {
    match r.below(9) {
        0 => 0,
        1 => n + 1,
        2 => n.saturating_sub(1),
        3 => n + 2,
        4 => n + 4,
        5 => n * 2 + 4,
        6 => n / 2,
        7 => n + 256,
        _ => 1 << r.below(20),
    }
}

/// Changes the numbers, usages, formats or names of a line.
fn change_line(r: &mut Rng, line: &str, names: &[String]) -> String {
    let mut words: Vec<String> = line.split(' ').map(String::from).collect();
    let i = 1.min(words.len() - 1) + r.below(words.len().max(2) - 1);
    let i = i.min(words.len() - 1);
    let (key, value) = match words[i].split_once('=') { Some((k, v)) => (format!("{k}="), v.to_string()), None => (String::new(), words[i].clone()) };
    let new = if key == "format=" {
        r.pick(FORMATS).to_string()
    } else if key == "usage=" {
        let mut all: Vec<&str> = value.split('|').collect();
        if all.len() > 1 && r.one_in(2) { all.remove(r.below(all.len())); } else { all.push(if words[0] == "buffer" { r.pick(&["MAP_READ", "INDEX", "STORAGE", "0x400"]) } else { r.pick(&["STORAGE_BINDING", "RENDER_ATTACHMENT", "TRANSIENT_ATTACHMENT", "0x400"]) }); }
        all.join("|")
    } else if key.ends_with("aspect=") {
        r.pick(&["All", "DepthOnly", "StencilOnly", "Plane0", "Plane1"]).to_string()
    } else if key == "dim=" && words[0] == "texture" {
        r.pick(&["D1", "D2", "D3"]).to_string()
    } else if key == "dim=" {
        r.pick(&["D1", "D2", "D2Array", "Cube", "CubeArray", "D3"]).to_string()
    } else if value.starts_with(|c: char| c.is_ascii_digit()) {
        // One of the numbers of `4x4x1` or `0+16`.
        let cut: Vec<usize> = value.char_indices().filter(|(_, c)| !c.is_ascii_digit()).map(|(i, _)| i).collect();
        let k = r.below(cut.len() + 1);
        let from = if k == 0 { 0 } else { cut[k - 1] + 1 };
        let to = cut.get(k).copied().unwrap_or(value.len());
        match value[from..to].parse() { Ok(n) => format!("{}{}{}", &value[..from], change_number(r, n), &value[to..]), Err(_) => value }
    } else if names.contains(&value) {
        // Something of the same kind, more often than not.
        let same: Vec<&String> = names.iter().filter(|n| n[..1] == value[..1]).collect();
        r.pick(&same).to_string()
    } else {
        value
    };
    words[i] = key + &new;
    words.join(" ")
}

fn mutate(r: &mut Rng, lines: &mut Vec<String>) {
    let names: Vec<String> = lines.iter().filter_map(|l| { let mut w = l.split(' '); if MAKERS.contains(&w.next().unwrap()) { w.next().map(String::from) } else { None } }).collect();
    // The first three open the device.
    let i = 3 + r.below(lines.len() - 3);
    if lines[i].contains('\n') { return; }
    let is_shader = lines[i].starts_with("shader");
    match r.below(12) {
        0 => { let n = r.pick(&names).clone(); lines.insert(i, format!("destroy {n}")); }
        1 => { let n = r.pick(&names).clone(); lines.insert(i, format!("drop {n}")); }
        2 if !is_shader => { lines.remove(i); }
        3 if !is_shader => { let l = lines[i].clone(); lines.insert(i, l); }
        4 if !is_shader && i + 1 < lines.len() && !lines[i + 1].starts_with("shader") && !lines[i + 1].contains('\n') => lines.swap(i, i + 1),
        5 => { let l = r.pick(&["lose", "poll now", "submitted", "poll wait"]).to_string(); lines.insert(i, l); }
        _ if !is_shader => lines[i] = change_line(r, &lines[i], &names),
        _ => {}
    }
}

pub fn all(to: &Path, seed: u64, files: usize) {
    std::fs::create_dir_all(to).unwrap();
    for n in 0..files {
        let mut r = Rng::new(seed, n);
        let mut lines = script(&mut r);
        for _ in 0..*r.pick(&[0, 1, 1, 1, 2, 2, 3]) { mutate(&mut r, &mut lines); }
        std::fs::write(to.join(format!("{seed}_{n:05}.calls")), lines.join("\n") + "\n").unwrap();
    }
}
