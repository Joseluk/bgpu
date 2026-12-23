//! Acceleration structures, ray tracing pipelines and passes. Each command buffer does one thing, and may have one thing wrong;
//! only the last submission mixes builds and traces.
use super::Rng;
use std::fmt::Write as _;

const SHADERS: &str = "\
shader sh label=sh <<
enable wgpu_ray_tracing_pipeline;
enable wgpu_ray_query;
var<ray_payload> payload: u32;
var<incoming_ray_payload> incoming: u32;
struct Now { a: u32, b: u32 }
var<immediate> now: Now;
@group(0) @binding(0) var<storage, read_write> count: u32;
@group(0) @binding(1) var s: acceleration_structure;
@group(1) @binding(0) var<uniform> u: vec4u;
@ray_generation fn ga() { count = 1u; }
@ray_generation fn gb() { count = u.x; traceRay(s, RayDesc(0u, 0xFFu, 0.1, 100.0, vec3f(0.0), vec3f(0.0, 0.0, 1.0)), &payload); }
@ray_generation fn gc() { count = now.a + now.b; }
@miss @incoming_payload(incoming) fn miss() {}
@closest_hit @incoming_payload(incoming) fn hit() { incoming = 1u; }
@any_hit @incoming_payload(incoming) fn any() { incoming = 2u; }
@compute @workgroup_size(1) fn query() {
    var r: ray_query;
    rayQueryInitialize(&r, s, RayDesc(0u, 0xFFu, 0.1, 100.0, vec3f(0.0), vec3f(0.0, 0.0, 1.0)));
    rayQueryProceed(&r);
    count = rayQueryGetCommittedIntersection(&r).kind;
}
.
layout l0 0:RAY_GENERATION|COMPUTE:storage 1:RAY_GENERATION|COMPUTE:tlas label=l0
layout l1 0:RAY_GENERATION:uniform:dynamic label=l1
pipelinelayout y l0 l1 label=y immediates=8
compute q module=sh entry=query layout=y label=q
raypipeline na gmodule=sh gentry=ga mmodule=sh layout=y label=na
raypipeline nb gmodule=sh gentry=gb mmodule=sh hits=sh:hit layout=y label=nb
raypipeline nc gmodule=sh gentry=gb mmodule=sh hits=sh:hit,sh:hit/sh:any layout=y label=nc depth=2
raypipeline nd gmodule=sh gentry=gc mmodule=sh label=nd
getlayout l2 nd 0
buffer out usage=STORAGE|COPY_SRC size=16 label=out
buffer uni usage=UNIFORM|COPY_DST size=1024 label=uni
buffer arg usage=INDIRECT|COPY_DST size=32 label=arg
group gu l1 0:uni@0+16 label=gu
group gd l2 0:out label=gd
";

/// A geometry, as it is written where the structure is made.
struct Part { is_box: bool, vertices: u64, indices: Option<(&'static str, u64)>, stride: u64, flags: u64, format: &'static str }
struct Blas { name: String, parts: Vec<Part>, moves: bool, compacts: bool, returns: bool, is_box: bool, is_good: bool, is_built: bool }
struct Tlas { name: String, max: u64, returns: bool }

struct World<'a> { r: &'a mut Rng, out: String, blases: Vec<Blas>, tlases: Vec<Tlas>, gone: Vec<&'static str>, count: u32, has_pipelines: bool, has_formats: bool, has_structures: bool, most_parts: usize }

/// One of the numbers of a text changed.
fn alter(r: &mut Rng, text: &str) -> String {
    let places: Vec<(usize, usize)> = {
        let b = text.as_bytes();
        let mut v = vec![];
        let mut i = 0;
        while i < b.len() {
            let from = i;
            while i < b.len() && b[i].is_ascii_digit() { i += 1; }
            // Only whole numbers, not those of names and formats.
            let is_alone = |c: Option<&u8>| c.is_none_or(|c| !c.is_ascii_alphanumeric());
            if i > from && is_alone(from.checked_sub(1).map(|k| &b[k])) && is_alone(b.get(i)) { v.push((from, i)); }
            i = i.max(from + 1);
        }
        v
    };
    if places.is_empty() { return text.into(); }
    let &(from, to) = r.pick(&places);
    let n: u64 = text[from..to].parse().unwrap();
    let new = *r.pick(&[0, n + 1, n + 3, n + 4, n + 8, n * 2, n / 2, 16, 24, 16777215, 16777216, 4294967295]);
    // Masks and flags are small.
    let new = if n < 256 && text[to..].starts_with('/') && text[..from].ends_with('/') && new > 255 && r.one_in(2) { 255 } else { new };
    format!("{}{new}{}", &text[..from], &text[to..])
}

/// The two sides only read these numbers if they fit.
fn clamp(word: &str) -> String {
    let (head, parts) = word.rsplit_once(':').unwrap();
    let kind = head.rsplit(':').next().unwrap();
    let fixed: Vec<String> = parts.split(';').map(|p| {
        let mut v: Vec<String> = p.split('/').map(String::from).collect();
        if v[0] != "-" && !p.is_empty() {
            let small = |s: &mut String, most: u64| if let Ok(n) = s.parse::<u64>() { *s = n.min(most).to_string(); };
            match kind { "t" => {
                    small(&mut v[7], 3);
                    // Clears go by words, so what is read starts at one. An odd stride is refused before that.
                    if let Ok(n) = v[2].parse::<u64>() { if n % 2 == 0 { v[2] = (n & !3).to_string(); } }
                    if v[5] == "Uint16" { if let Ok(n) = v[9].parse::<u64>() { v[9] = (n & !1).to_string(); } }
                }
                "x" => small(&mut v[4], 3), _ => { small(&mut v[2], 255); small(&mut v[4], 7) } }
        }
        v.join("/")
    }).collect();
    format!("{head}:{}", fixed.join(";"))
}

impl World<'_> {
    fn say(&mut self, line: &str) { self.out += line; self.out.push('\n'); }

    fn buffer(&mut self, all: &[&'static str]) -> &'static str { self.r.pick(all) }

    fn add_blas(&mut self) {
        self.count += 1;
        let name = format!("b{}", self.count);
        let is_box = self.r.one_in(3);
        let mut parts = vec![];
        for _ in 0..*self.r.pick(&[1, 1, 1, 2, 3]) {
            let (format, least) = *self.r.pick(&[("Float32x3", 12), ("Float32x3", 12), ("Float32x2", 8), ("Snorm16x4", 8)]);
            let indices = if self.r.one_in(2) { Some((*self.r.pick(&["Uint16", "Uint32"]), 3 * self.r.below(4))) } else { None };
            let stride = if is_box { *self.r.pick(&[24, 32]) } else { least + 4 * self.r.below(2) };
            parts.push(Part { is_box, vertices: 1 + self.r.below(6), indices, stride, flags: self.r.below(4), format });
        }
        let (moves, compacts, returns) = (!is_box && self.r.one_in(5), self.r.one_in(3), self.r.one_in(5));
        let text: Vec<String> = parts.iter().map(|p| if p.is_box { format!("{}/{}", p.vertices, p.flags) } else {
            let (f, n) = p.indices.map_or(("-", "-".into()), |(f, n)| (f, n.to_string()));
            format!("{}/{}/{f}/{n}/{}", p.format, p.vertices, p.flags)
        }).collect();
        let mut flags = vec![];
        if moves { flags.push("USE_TRANSFORM"); }
        if compacts { flags.push("ALLOW_COMPACTION"); }
        if returns { flags.push("ALLOW_RAY_HIT_VERTEX_RETURN"); }
        if self.r.one_in(4) { flags.push("PREFER_FAST_BUILD"); }
        self.say(&format!("blas {name} {}={} flags={} label={name}", if is_box { "boxes" } else { "triangles" }, text.join(","), flags.join("|")));
        let is_good = self.has_structures && parts.len() <= self.most_parts && (is_box || self.has_formats || parts.iter().all(|p| p.format == "Float32x3"));
        self.blases.push(Blas { name, parts, moves, compacts, returns, is_box, is_good, is_built: false });
    }

    fn add_tlas(&mut self) {
        self.count += 1;
        let name = format!("t{}", self.count);
        let (max, returns) = (self.r.below(6), self.r.one_in(6));
        self.say(&format!("tlas {name} max={max} flags={} label={name}", if returns { "ALLOW_RAY_HIT_VERTEX_RETURN" } else { "" }));
        self.say(&format!("group g{name} l0 0:out 1:{name} label=g{name}"));
        self.tlases.push(Tlas { name, max, returns });
    }

    /// What builds a bottom level structure as it should be.
    fn geometry(&mut self, i: usize) -> String {
        let (name, moves, is_box, n) = { let b = &self.blases[i]; (b.name.clone(), b.moves, b.is_box, b.parts.len()) };
        let mut all = vec![];
        for k in 0..n {
            let v = self.buffer(&["v0", "v1"]);
            let first = self.r.below(3);
            let fewer = self.r.one_in(3);
            let (ib, ia, tb, ta) = (self.buffer(&["i0", "v1"]), 2 * self.r.below(3), self.buffer(&["i0", "v0"]), 16 * self.r.below(4));
            let p = &self.blases[i].parts[k];
            let vertices = if fewer { p.vertices - 1 } else { p.vertices };
            if is_box { all.push(format!("{v}/{}/{}/{vertices}/{}", first * 8, p.stride, p.flags)); continue; }
            let indices = p.indices.map_or("-/-".into(), |(f, n)| format!("{f}/{n}"));
            let at = if p.indices.is_some() { format!("{ib}/{ia}") } else { "-/-".into() };
            let transform = if moves { format!("{tb}/{ta}") } else { "-/-".into() };
            all.push(format!("{v}/{first}/{}/{}/{vertices}/{indices}/{}/{at}/{transform}", p.stride, p.format, p.flags));
        }
        format!("{name}:{}:{}", if is_box { "x" } else { "t" }, all.join(";"))
    }

    /// What builds a top level structure with some of these.
    fn instances(&mut self, t: usize, from: &[usize]) -> String {
        let (name, max, returns) = { let t = &self.tlases[t]; (t.name.clone(), t.max, t.returns) };
        let from: Vec<usize> = from.iter().copied().filter(|&i| !returns || self.blases[i].returns).collect();
        let mut all = vec![];
        for _ in 0..max {
            if from.is_empty() || self.r.one_in(5) { all.push("-".into()); continue; }
            let b = *self.r.pick(&from);
            let index = if self.has_pipelines && self.r.one_in(3) { self.r.below(3) } else { 0 };
            all.push(format!("{}/{}/{}/{index}/{}/{}", self.blases[b].name, self.r.below(9), self.r.below(256), self.r.below(6), self.r.below(9)));
        }
        format!("{name}:i:{}", all.join(";"))
    }

    fn spoil(&mut self, word: String) -> String { let w = alter(self.r, &word); clamp(&w) }

    /// Whether the buffers that builds read are all there.
    fn is_whole(&self) -> bool { self.gone.is_empty() }

    fn build(&mut self) {
        let some: Vec<usize> = (0..self.blases.len()).filter(|_| self.r.one_in(2)).collect();
        let mut words: Vec<String> = some.iter().map(|&i| self.geometry(i)).collect();
        let is_wrong = !words.is_empty() && self.r.one_in(3);
        if is_wrong {
            let k = self.r.below(words.len() as u64) as usize;
            words[k] = self.spoil(words[k].clone());
        }
        let is_sure = !is_wrong && self.is_whole() && some.iter().all(|&i| self.blases[i].is_good);
        if is_sure {
            for &i in &some { self.blases[i].is_built = true; }
            // The top level ones only have what is built by then.
            let ready: Vec<usize> = (0..self.blases.len()).filter(|&i| self.blases[i].is_built).collect();
            if self.r.one_in(2) { for t in 0..self.tlases.len() { if self.r.one_in(2) { let w = self.instances(t, &ready); words.push(w); } } }
        }
        self.record(&[format!("build {}", words.join(" "))]);
    }

    fn build_one_tlas(&mut self) {
        let t = self.r.below(self.tlases.len() as u64) as usize;
        let ready: Vec<usize> = (0..self.blases.len()).filter(|&i| self.blases[i].is_built || self.r.one_in(20)).collect();
        let mut w = self.instances(t, &ready);
        if self.r.one_in(4) { w = self.spoil(w); }
        // More than it was made for, if none was left out.
        if self.r.one_in(8) && !ready.is_empty() { let b = *self.r.pick(&ready); w += &format!("{}{}/0/255/0/0/0", if w.ends_with(':') { "" } else { ";" }, self.blases[b].name); }
        self.record(&[format!("build {w}")]);
    }

    fn record(&mut self, calls: &[String]) {
        self.say("encoder e label=e");
        for c in calls { self.say(&format!("e.{c}")); }
        self.say("finish e k");
        self.say("submit k");
    }

    /// The group of a structure.
    fn group(&mut self) -> String { let t = self.r.below(self.tlases.len() as u64) as usize; format!("g{}", self.tlases[t].name) }

    fn query(&mut self) -> Vec<String> {
        let mut all = vec!["e.compute c".into(), "c.pipeline q".into()];
        for _ in 0..1 + self.r.below(2) {
            all.push(format!("c.group 0 {}", self.group()));
            all.push(format!("c.group 1 gu {}", 256 * self.r.below(4)));
            all.push("c.dispatch 1 1 1".into());
        }
        all.push("c.end".into());
        all
    }

    fn trace(&mut self) -> Vec<String> {
        let mut all: Vec<String> = vec![format!("e.rays r{}", if self.r.one_in(2) { " label=r" } else { "" })];
        let mut depth = 0;
        for _ in 0..1 + self.r.below(4) {
            let pipeline = *self.r.pick(&["na", "nb", "nb", "nc", "nc", "nd"]);
            if !self.r.one_in(15) { all.push(format!("r.pipeline {pipeline}")); }
            let group = if pipeline == "nd" { "gd".into() } else { self.group() };
            if !self.r.one_in(15) { all.push(format!("r.group 0 {group}")); }
            if !self.r.one_in(15) { let at = if self.r.one_in(20) { 100 } else { 256 * self.r.below(4) }; all.push(format!("r.group 1 gu {at}")); }
            if !self.r.one_in(8) { all.push(format!("r.immediates {} {}", self.r.pick(&[0, 0, 0, 4]), self.r.pick(&[8, 8, 8, 4]))); }
            match self.r.below(12) {
                0 => { all.push("r.push a".into()); depth += 1; }
                1 if depth > 0 || self.r.one_in(6) => { all.push("r.pop".into()); depth -= 1; }
                2 => all.push("r.marker m".into()),
                3 => all.push(format!("r.group {} -", self.r.below(3))),
                _ => {}
            }
            if self.r.one_in(3) {
                let at = 4 * self.r.below(6);
                all.push(format!("r.indirect {} {at}", if self.r.one_in(12) { "out" } else { "arg" }));
            } else {
                let size: Vec<String> = (0..3).map(|_| self.r.pick(&[1, 1, 2, 10, 0]).to_string()).collect();
                let line = format!("r.trace {}", size.join(" "));
                all.push(if self.r.one_in(10) { alter(self.r, &line) } else { line });
            }
        }
        while depth > 0 && !self.r.one_in(10) { all.push("r.pop".into()); depth -= 1; }
        all.push("r.end".into());
        all
    }

    fn step(&mut self) {
        match self.r.below(20) {
            0..=4 => self.build(),
            5..=8 => self.build_one_tlas(),
            9..=10 => { self.say("encoder e"); for l in self.query() { self.say(&l); } self.say("finish e k\nsubmit k"); }
            11..=14 => { self.say("encoder e label=e"); for l in self.trace() { self.say(&l); } self.say("finish e k\nsubmit k"); }
            15..=16 => {
                // Compaction, step by step, with one left out here and there.
                let b = self.r.below(self.blases.len() as u64) as usize;
                let name = self.blases[b].name.clone();
                if !self.r.one_in(8) { self.say(&format!("prepare {name}")); }
                if self.r.one_in(3) { self.say(&format!("prepare {name}")); }
                if !self.r.one_in(8) { let l = *self.r.pick(&["poll now", "poll wait"]); self.say(l); }
                self.say(&format!("ready {name}"));
                self.count += 1;
                let made = format!("b{}", self.count);
                self.say(&format!("compact {made} {name}"));
                self.say(&format!("prepare {made}"));
                if self.r.one_in(3) { self.record(&[format!("build {made}:t:")]); }
                let t = self.r.below(self.tlases.len() as u64) as usize;
                if self.blases[b].compacts && self.tlases[t].max > 0 { let t = self.tlases[t].name.clone(); self.record(&[format!("build {t}:i:{made}/0/255/0/0/0")]); }
            }
            17 => {
                let b = self.r.below(self.blases.len() as u64) as usize;
                if self.blases.len() > 1 { let b = self.blases.remove(b); self.say(&format!("drop {}", b.name)); }
            }
            18 => if self.r.one_in(2) { self.add_blas() } else { self.add_tlas() },
            _ => if self.r.one_in(4) {
                let b = self.buffer(&["v0", "v1", "i0"]);
                if !self.gone.contains(&b) { self.gone.push(b); self.say(&format!("destroy {b}")); }
            } else { self.say("write v0 0 64"); },
        }
    }

    /// Several command buffers, of builds and of traces in the same ones.
    fn finish(&mut self) {
        let n = 1 + self.r.below(3);
        for k in 0..n {
            self.say("encoder e label=e");
            for _ in 0..1 + self.r.below(3) {
                match self.r.below(4) {
                    0 => { let i = self.r.below(self.blases.len() as u64) as usize; let w = self.geometry(i); self.say(&format!("e.build {w}")); }
                    1 => {
                        let t = self.r.below(self.tlases.len() as u64) as usize;
                        let all: Vec<usize> = (0..self.blases.len()).collect();
                        let w = self.instances(t, &all);
                        self.say(&format!("e.build {w}"));
                    }
                    2 => for l in self.query() { self.say(&l); },
                    _ => for l in self.trace() { self.say(&l); },
                }
            }
            self.say(&format!("finish e k{k}"));
        }
        let names: Vec<String> = (0..n).map(|k| format!("k{k}")).collect();
        self.say(&format!("submit {}", names.join(" ")));
    }
}

pub fn file(r: &mut Rng) -> String {
    let mut out = format!("instance{}\nadapter\n", if r.one_in(4) { " flags=0x0" } else { "" });
    let has_pipelines = !r.one_in(12);
    let mut features = vec!["EXPERIMENTAL_RAY_QUERY", "IMMEDIATES", "EXTENDED_ACCELERATION_STRUCTURE_VERTEX_FORMATS", "EXPERIMENTAL_RAY_HIT_VERTEX_RETURN"];
    if has_pipelines { features.push("EXPERIMENTAL_RAY_TRACING_PIPELINES"); if !r.one_in(5) { features.push("EXPERIMENTAL_RAY_TRACING_PIPELINES_INDIRECT"); } }
    if r.one_in(10) { features.remove(r.below(3) as usize); }
    let most_parts = *r.pick(&[4, 4, 2]);
    writeln!(out, "device d label=dev queue=q features={} experimental limits=max_blas_primitive_count:1000,max_blas_geometry_count:{},max_tlas_instance_count:5,max_acceleration_structures_per_shader_stage:4,max_ray_dispatch_count:1000,max_ray_recursion_depth:2,max_immediate_size:64", features.join("|"), most_parts).unwrap();
    out += SHADERS;
    out += "buffer v0 usage=BLAS_INPUT|COPY_DST size=512 label=v0\nbuffer v1 usage=BLAS_INPUT|COPY_DST size=512 label=v1\nbuffer i0 usage=BLAS_INPUT|COPY_DST size=256 label=i0\n";
    let mut w = World { r, out, blases: vec![], tlases: vec![], gone: vec![], count: 0, has_pipelines, has_formats: features.iter().any(|f| f.starts_with("EXTENDED")), has_structures: has_pipelines || features.contains(&"EXPERIMENTAL_RAY_QUERY"), most_parts };
    for _ in 0..2 + w.r.below(3) { w.add_blas(); }
    for _ in 0..1 + w.r.below(3) { w.add_tlas(); }
    for _ in 0..5 + w.r.below(20) { w.step(); }
    w.finish();
    w.out
}
