//! What a file can hold: one call on each line. Names are the file's own; `=` marks what is optional.
//!
//!     instance flags=A|B features=.. limits=name:n,.. type=Cpu   an instance whose adapter is like that
//!     adapter fallback buckets prefer=LowPower                   the adapter that later calls open devices from
//!     device D label= queue= features= limits= base=webgl2 experimental   which later calls use
//!     use D
//!     buffer B size= usage=A|B mapped label=
//!     ...
//!
//! For each call it writes the line, then `  = answer` if it answers something, `  ! kind: text` for each error, and
//! `  > call` for each call that reaches the back end.
use crate::args::{self, list, narrow, number, span, Line};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::{Arc, Mutex};
use wgpu_core as wgc;
use wgpu_hal as hal;
use wgpu_hal::noop::journal;
use wgpu_types as wgt;
use wgt::error::{ErrorFilter, WebGpuError};

mod pipelines;
mod rays;
mod render;

type Status = Arc<Mutex<String>>;

struct Buf {
    raw: Arc<wgc::resource::Buffer>,
    status: Status,
}

#[derive(Default)]
struct Run {
    out: String,
    instance: Option<Arc<wgc::instance::Instance>>,
    adapter: Option<Arc<wgc::instance::Adapter>>,
    devices: HashMap<String, Dev>,
    current: String,
    buffers: HashMap<String, Buf>,
    textures: HashMap<String, Arc<wgc::resource::Texture>>,
    views: HashMap<String, Arc<wgc::resource::TextureView>>,
    externals: HashMap<String, Arc<wgc::resource::ExternalTexture>>,
    samplers: HashMap<String, Arc<wgc::resource::Sampler>>,
    query_sets: HashMap<String, Arc<wgc::resource::QuerySet>>,
    shaders: HashMap<String, Arc<wgc::pipeline::ShaderModule>>,
    layouts: HashMap<String, Arc<wgc::binding_model::BindGroupLayout>>,
    pipeline_layouts: HashMap<String, Arc<wgc::binding_model::PipelineLayout>>,
    groups: HashMap<String, Arc<wgc::binding_model::BindGroup>>,
    compute: HashMap<String, Arc<wgc::pipeline::ComputePipeline>>,
    render: HashMap<String, Arc<wgc::pipeline::RenderPipeline>>,
    caches: HashMap<String, Arc<wgc::pipeline::PipelineCache>>,
    encoders: HashMap<String, Arc<wgc::command::CommandEncoder>>,
    passes: HashMap<String, wgc::command::ComputePass>,
    render_passes: HashMap<String, wgc::command::RenderPass>,
    bundle_encoders: HashMap<String, wgc::command::RenderBundleEncoder>,
    bundles: HashMap<String, Arc<wgc::command::RenderBundle>>,
    ray_pipelines: HashMap<String, Arc<wgc::ray_tracing_pipeline::RayTracingPipeline>>,
    blases: HashMap<String, Arc<wgc::resource::Blas>>,
    tlases: HashMap<String, Arc<wgc::resource::Tlas>>,
    ray_passes: HashMap<String, wgc::command::RayTracingPass>,
    commands: HashMap<String, Arc<wgc::command::CommandBuffer>>,
    /// Where to write the traces of the devices, if they are to have one, and how many there are.
    traces: Option<std::path::PathBuf>,
    traced: usize,
}

#[derive(Clone)]
struct Dev {
    raw: Arc<wgc::device::Device>,
    queue: Arc<wgc::device::queue::Queue>,
    lost: Status,
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\n', "\\n")
}

/// Answers each file of `from`. One that makes wgpu itself panic, or worse, says nothing about how things ought to be. If
/// the files are only made for this (`made`), it is taken away, so that the other side does not get it. Otherwise it is an
/// error.
///
/// The work is done by another process, which is started again after the file that ended it.
pub fn all(from: &Path, to: &Path, made: bool) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(to).unwrap() {
        let path = e.unwrap().path();
        if path.extension().is_some_and(|e| e == "wgpu") { std::fs::remove_file(path).unwrap(); }
    }
    let at = to.join("running.txt");
    loop {
        let _ = std::fs::remove_file(&at);
        let me = std::env::current_exe().unwrap();
        let status = std::process::Command::new(me).arg(if made { "answer-made" } else { "answer" }).arg(from).arg(to).stderr(std::process::Stdio::null()).status().unwrap();
        if status.success() { break; }
        let path = std::path::PathBuf::from(std::fs::read_to_string(&at).expect("it must have begun a file"));
        println!("wgpu dies of {}", path.file_name().unwrap().to_string_lossy());
        if !made { std::process::exit(1); }
        std::fs::rename(&path, path.with_extension("panics")).unwrap();
    }
    let _ = std::fs::remove_file(&at);
}

/// Answers the files that have no answer yet.
pub fn answer(from: &Path, to: &Path, made: bool) {
    let mut panics: std::collections::BTreeMap<String, usize> = Default::default();
    for e in std::fs::read_dir(from).unwrap() {
        let path = e.unwrap().path();
        let out = to.join(path.file_name().unwrap()).with_extension("wgpu");
        if path.extension().is_none_or(|e| e != "calls") || out.exists() { continue; }
        std::fs::write(to.join("running.txt"), path.to_str().unwrap()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap().replace('\r', "");
        match std::panic::catch_unwind(|| file(&text)) {
            Ok(answers) => std::fs::write(out, answers).unwrap(),
            Err(e) => {
                let why = e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                *panics.entry(why.chars().take(120).collect()).or_default() += 1;
                if !made { println!("wgpu panics in {}: {}", path.display(), escape(&why)); std::process::exit(1); }
                std::fs::rename(&path, path.with_extension("panics")).unwrap();
            }
        }
    }
    for (why, n) in panics { println!("wgpu panics in {n} files: {}", escape(&why)); }
}

/// Has each device of each file write a trace in a folder of its own. Encoders do not change the states of resources here.
#[cfg(feature = "trace")]
pub fn trace(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).unwrap() {
        let path = e.unwrap().path();
        if path.extension().is_none_or(|e| e != "calls") { continue; }
        let text = std::fs::read_to_string(&path).unwrap().replace('\r', "");
        let traces = to.join(path.file_stem().unwrap());
        let _ = std::fs::remove_dir_all(&traces);
        if std::panic::catch_unwind(|| run(&text, Run { traces: Some(traces.clone()), ..Default::default() })).is_err() {
            println!("wgpu panics when it traces {}", path.display());
        }
    }
}

fn file(text: &str) -> String { run(text, Run::default()) }

fn run(text: &str, mut r: Run) -> String {
    journal::start();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.is_empty() || line.starts_with('#') { continue; }
        // Text that goes with a call follows it, up to a line with a dot.
        let mut body = String::new();
        if line.ends_with(" <<") {
            for l in lines.by_ref().take_while(|l| *l != ".") { body += l; body.push('\n'); }
        }
        r.step(line, &body);
    }
    let out = std::mem::take(&mut r.out);
    drop(r);
    out
}

/// What a name stands for, or an end of the call: it may have been dropped.
macro_rules! get {
    ($map:expr, $name:expr) => {
        match $map.get($name) { Some(x) => x.clone(), None => return Some(format!("no {}", $name)) }
    };
}

impl Run {
    #[cfg(not(feature = "trace"))]
    fn next_trace(&mut self) -> wgt::Trace { wgt::Trace::Off }

    #[cfg(feature = "trace")]
    fn next_trace(&mut self) -> wgt::Trace {
        let Some(to) = &self.traces else { return wgt::Trace::Off };
        let to = to.join(self.traced.to_string());
        self.traced += 1;
        std::fs::create_dir_all(&to).unwrap();
        wgt::Trace::Directory(to)
    }

    fn step(&mut self, line: &str, body: &str) {
        writeln!(self.out, "{line}").unwrap();
        let l = Line::new(line.trim_end_matches(" <<"));
        let kinds = [ErrorFilter::Validation, ErrorFilter::OutOfMemory, ErrorFilter::Internal];
        let before = self.devices.get(&self.current).map(|d| d.raw.clone());
        if let Some(d) = &before { for k in kinds { d.push_error_scope(k); } }
        let answer = self.call(&l, body);
        if let Some(a) = answer { writeln!(self.out, "  = {}", escape(&a)).unwrap(); }
        if let Some(d) = &before {
            // A device that is lost has no scopes to end.
            for _ in kinds { if let Ok(Some(e)) = d.pop_error_scope() { writeln!(self.out, "  ! {:?}: {}", e.webgpu_error_type(), escape(&e.to_string())).unwrap(); } }
        }
        for h in journal::take() { writeln!(self.out, "  > {h}").unwrap(); }
    }

    fn dev(&self) -> Dev { self.devices[&self.current].clone() }

    /// The adapter as it is, but for some of its downlevel flags.
    fn lesser_adapter(&self, a: &wgc::instance::Adapter, without: wgt::DownlevelFlags) -> Arc<wgc::instance::Adapter> {
        let instance = self.instance.as_ref().unwrap();
        let mut hal = unsafe { instance.raw(wgt::Backend::Noop).unwrap().enumerate_adapters(None, &Default::default()) }.remove(0);
        (hal.info, hal.features, hal.capabilities.limits) = (a.get_info(), a.features(), a.limits());
        hal.capabilities.downlevel.flags.remove(without);
        unsafe { instance.create_adapter_from_hal(hal) }
    }

    fn call(&mut self, l: &Line, body: &str) -> Option<String> {
        let name = l.word(0).to_string();
        let label = l.label();
        match l.op {
            "instance" => {
                let limits = l.key("limits").map(|s| args::limits(wgt::Limits::unlimited(), s));
                let desc = wgt::InstanceDescriptor {
                    backends: if l.has("none") { wgt::Backends::empty() } else { wgt::Backends::NOOP },
                    flags: l.key("flags").map_or(wgt::InstanceFlags::VALIDATION_INDIRECT_CALL, args::instance_flags),
                    memory_budget_thresholds: Default::default(),
                    backend_options: wgt::BackendOptions {
                        noop: wgt::NoopBackendOptions {
                            enable: !l.has("disabled"),
                            features: l.key("features").map(args::features),
                            limits,
                            device_type: l.key("type").map(args::device_type),
                            subgroup_min_size: l.opt("min"),
                            subgroup_max_size: l.opt("max"),
                        },
                        ..Default::default()
                    },
                    display: None,
                };
                self.instance = Some(wgc::instance::Instance::new("oracle", desc, None));
                self.adapter = None;
                None
            }
            "adapter" => {
                let desc = wgt::RequestAdapterOptions {
                    power_preference: l.key("prefer").map_or(wgt::PowerPreference::None, args::preference),
                    force_fallback_adapter: l.has("fallback"),
                    compatible_surface: None,
                    apply_limit_buckets: l.has("buckets"),
                };
                match self.instance.as_ref().unwrap().request_adapter(&desc, wgt::Backends::all()) {
                    Ok(mut a) => {
                        if let Some(s) = l.key("without") { a = self.lesser_adapter(&a, args::downlevel_flags(s)); }
                        let i = a.get_info();
                        let bucket = i.limit_bucket.as_ref().map_or("-".into(), |b| b.name.to_string());
                        let text = format!("{} {:?} {}..{} bucket={bucket} {} {}", i.name, i.device_type, i.subgroup_min_size, i.subgroup_max_size, a.features(), limits_text(&a.limits()));
                        self.adapter = Some(a);
                        Some(text)
                    }
                    Err(e) => { self.adapter = None; Some(e.to_string()) }
                }
            }
            "device" => {
                self.adapter.as_ref()?;
                let base = match l.key("base") { Some("webgl2") => wgt::Limits::downlevel_webgl2_defaults(), Some("downlevel") => wgt::Limits::downlevel_defaults(), Some("adapter") => self.adapter.as_ref()?.limits(), _ => wgt::Limits::defaults() };
                let desc = wgt::DeviceDescriptor {
                    label: label.clone(),
                    required_features: l.key("features").map_or(wgt::Features::empty(), args::features),
                    required_limits: args::limits(base, l.key("limits").unwrap_or("")),
                    default_queue: wgt::QueueDescriptor { label: l.key("queue").map(Into::into) },
                    experimental_features: if l.has("experimental") { unsafe { wgt::ExperimentalFeatures::enabled() } } else { wgt::ExperimentalFeatures::disabled() },
                    memory_hints: Default::default(),
                    trace: self.next_trace(),
                };
                match self.adapter.as_ref()?.request_device(&desc) {
                    Ok((raw, queue)) => {
                        let lost: Status = Default::default();
                        let to = lost.clone();
                        raw.set_device_lost_closure(Box::new(move |reason, text| *to.lock().unwrap() = format!("{reason:?} {text}")));
                        let text = format!("{} {}", raw.features(), limits_text(raw.limits()));
                        self.devices.insert(name.clone(), Dev { raw, queue, lost });
                        self.current = name;
                        Some(text)
                    }
                    Err(e) => Some(e.to_string()),
                }
            }
            "use" => { get!(self.devices, &name); self.current = name; None }
            "close" => { self.devices.remove(&name); None }
            "lost" => { let d = self.dev(); let t = d.lost.lock().unwrap().clone(); Some(t) }
            "lose" => { self.dev().raw.destroy(); None }
            "poll" => {
                let how = match l.word(0) {
                    "now" => wgt::PollType::Poll,
                    "wait" => wgt::PollType::Wait { submission_index: l.opt("index"), timeout: None },
                    w => panic!("poll {w}"),
                };
                Some(match self.dev().raw.poll(how) { Ok(s) => format!("{s:?}"), Err(e) => e.to_string() })
            }
            "submitted" => {
                let i = self.dev().queue.on_submitted_work_done(Box::new(|| ()));
                Some(format!("{i:?}"))
            }
            "buffer" => {
                let desc = wgt::BufferDescriptor { label, size: l.n("size", 16), usage: args::buffer_usages(l.key("usage").unwrap_or("")), mapped_at_creation: l.has("mapped") };
                let status: Status = Arc::new(Mutex::new(if l.has("mapped") { "Mapped Write" } else { "Unmapped" }.into()));
                let raw = if l.has("raw") { self.adopt_buffer(&desc, l) } else { self.dev().raw.create_buffer(&desc) };
                if raw.check_is_valid().is_err() { *status.lock().unwrap() = "Unmapped".into(); }
                self.buffers.insert(name, Buf { raw, status });
                None
            }
            "map" => {
                let b = get!(self.buffers, &name);
                let (offset, size) = span(l.word(2));
                let mode = match l.word(1) { "read" => wgc::resource::MapModeFlags::READ, "write" => wgc::resource::MapModeFlags::WRITE, w => wgc::resource::MapModeFlags::from_bits_retain(narrow(w)) };
                let to = b.status.clone();
                let old = std::mem::replace(&mut *b.status.lock().unwrap(), "Pending".into());
                let index = b.raw.map_async(mode, offset, size, Some(Box::new(move |r| {
                    *to.lock().unwrap() = match r { Ok(m) => format!("Mapped {m:?}"), Err(e) => format!("Failed: {e}") };
                })));
                if index.is_none() { *b.status.lock().unwrap() = old; }
                Some(format!("{index:?}"))
            }
            "status" => { let b = get!(self.buffers, &name); let t = b.status.lock().unwrap().clone(); Some(t) }
            "unmap" => {
                let b = get!(self.buffers, &name);
                let was = b.status.lock().unwrap().clone();
                b.raw.unmap();
                if was.starts_with("Mapped") { *b.status.lock().unwrap() = "Unmapped".into(); }
                None
            }
            "range" | "fill" | "read" => {
                let b = get!(self.buffers, &name);
                let (offset, size) = span(l.word(1));
                Some(match b.raw.get_mapped_range(offset, size) {
                    Err(e) => e.to_string(),
                    Ok(m) => match l.op {
                        "fill" if m.mode() == wgt::MapMode::Write => {
                            // Writes past the end of nothing are nothing.
                            if m.len() > 0 { unsafe { std::ptr::write_bytes(m.ptr().as_ptr(), l.num(2) as u8, m.len() as usize) }; }
                            format!("{} {:?}", m.len(), m.mode())
                        }
                        "read" if m.mode() == wgt::MapMode::Read => if m.len() == 0 { "[]".into() } else { format!("{:?}", &m.read_slice()[..(m.len() as usize).min(64)]) },
                        _ => format!("{} {:?}", m.len(), m.mode()),
                    },
                })
            }
            "write" => {
                let b = get!(self.buffers, &name);
                let n = l.num(2);
                let data: Vec<u8> = (0..n).map(|i| (i % 251) as u8 + 1).collect();
                self.dev().queue.write_buffer(b.raw.clone(), l.num(1), &data);
                None
            }
            "destroy" => {
                if let Some(x) = self.buffers.get(&name) {
                    let was = x.status.lock().unwrap().clone();
                    x.raw.destroy();
                    if was.starts_with("Mapped") { *x.status.lock().unwrap() = "Unmapped".into(); }
                } else if let Some(x) = self.textures.get(&name) { x.destroy() }
                else if let Some(x) = self.query_sets.get(&name) { x.destroy() }
                else if let Some(x) = self.externals.get(&name) { x.destroy() }
                else { return Some(format!("no {name}")); }
                None
            }
            "drop" => {
                let had = self.buffers.remove(&name).is_some() | self.textures.remove(&name).is_some() | self.views.remove(&name).is_some() | self.externals.remove(&name).is_some()
                    | self.samplers.remove(&name).is_some() | self.query_sets.remove(&name).is_some() | self.shaders.remove(&name).is_some() | self.layouts.remove(&name).is_some()
                    | self.pipeline_layouts.remove(&name).is_some() | self.groups.remove(&name).is_some() | self.compute.remove(&name).is_some() | self.render.remove(&name).is_some()
                    | self.caches.remove(&name).is_some() | self.encoders.remove(&name).is_some() | self.commands.remove(&name).is_some() | self.bundles.remove(&name).is_some()
                    | self.ray_pipelines.remove(&name).is_some() | self.blases.remove(&name).is_some() | self.tlases.remove(&name).is_some();
                if had { None } else { Some(format!("no {name}")) }
            }
            "texture" => {
                let desc = wgt::TextureDescriptor {
                    label,
                    size: args::extent(l.key("size").unwrap_or("4x4x1")),
                    mip_level_count: l.n("mips", 1),
                    sample_count: l.n("samples", 1),
                    dimension: l.key("dim").map_or(wgt::TextureDimension::D2, args::texture_dimension),
                    format: args::format(l.key("format").unwrap_or("rgba8unorm")),
                    usage: args::texture_usages(l.key("usage").unwrap_or("")),
                    view_formats: l.list("views").into_iter().map(args::format).collect(),
                    texture_binding_view_dimension: l.key("binding").map(args::view_dimension),
                };
                let made = if l.has("raw") { self.adopt_texture(&desc, l) } else { self.dev().raw.create_texture(&desc) };
                self.textures.insert(name, made);
                None
            }
            "written" => { let t = get!(self.textures, &name); unsafe { t.mark_externally_initialized() }; None }
            "built" => {
                // What native commands are said to build: names of either kind.
                let e = get!(self.encoders, &name);
                let blases: Vec<_> = l.words[1..].iter().filter_map(|n| self.blases.get(*n).cloned()).collect();
                let tlases: Vec<_> = l.words[1..].iter().filter_map(|n| self.tlases.get(*n).cloned()).collect();
                e.mark_acceleration_structures_built(&blases, &tlases);
                None
            }
            "native" => {
                // Something that the encoder of the back end is told directly.
                let e = get!(self.encoders, &name);
                let b = get!(self.buffers, l.word(1)).raw.clone();
                let raw = unsafe { b.as_hal::<hal::noop::Api>() };
                Some(unsafe { e.as_hal_mut::<hal::noop::Api, _, _>(|x| match (x, raw) {
                    (Some(x), Some(b)) => { hal::CommandEncoder::clear_buffer(x, &*b, 0..4); "recorded" }
                    (Some(_), None) => "no buffer",
                    (None, _) => "no encoder",
                }) }.into())
            }
            "view" => {
                let t = get!(self.textures, l.word(1));
                let mips = span(l.key("mips").unwrap_or("0"));
                let layers = span(l.key("layers").unwrap_or("0"));
                let desc = wgc::resource::TextureViewDescriptor {
                    label,
                    format: l.key("format").map(args::format),
                    dimension: l.key("dim").map(args::view_dimension),
                    usage: l.key("usage").map(args::texture_usages),
                    range: wgt::ImageSubresourceRange {
                        aspect: l.key("aspect").map_or(wgt::TextureAspect::All, args::aspect),
                        base_mip_level: mips.0, mip_level_count: mips.1, base_array_layer: layers.0, array_layer_count: layers.1,
                    },
                    swizzle: l.key("swizzle").map_or(Default::default(), args::swizzle),
                };
                self.views.insert(name, t.create_view(&desc));
                None
            }
            "sampler" => {
                let modes = l.key("address").map_or([wgt::AddressMode::ClampToEdge; 3], |s| { let v: Vec<_> = list(s).into_iter().map(args::address).collect(); [v[0], v[1], v[2]] });
                let float = |k: &str, d: f32| l.key(k).map_or(d, |s| s.parse().unwrap());
                let desc = wgc::resource::SamplerDescriptor {
                    label,
                    address_modes: modes,
                    mag_filter: l.key("mag").map_or(wgt::FilterMode::Nearest, args::filter),
                    min_filter: l.key("min").map_or(wgt::FilterMode::Nearest, args::filter),
                    mipmap_filter: l.key("mip").map_or(wgt::MipmapFilterMode::Nearest, args::mip_filter),
                    lod_min_clamp: float("lodmin", 0.0),
                    lod_max_clamp: float("lodmax", 32.0),
                    compare: l.key("compare").map(args::compare),
                    anisotropy_clamp: l.n("aniso", 1),
                    border_color: l.key("border").map(args::border),
                };
                self.samplers.insert(name, self.dev().raw.create_sampler(&desc));
                None
            }
            "queryset" => {
                let ty = match l.key("type").unwrap_or("occlusion") { "occlusion" => wgt::QueryType::Occlusion, "timestamp" => wgt::QueryType::Timestamp, s => wgt::QueryType::PipelineStatistics(args::statistics(s)) };
                self.query_sets.insert(name, self.dev().raw.create_query_set(&wgt::QuerySetDescriptor { label, ty, count: l.n("count", 4) }));
                None
            }
            "external" => {
                let format = args::external_format(l.key("format").unwrap_or("Rgba"));
                let mut planes = vec![];
                for v in l.list("planes") { planes.push(get!(self.views, v)); }
                let desc = wgt::ExternalTextureDescriptor {
                    label, width: 4, height: 4, format,
                    yuv_conversion_matrix: [0.0; 16], gamut_conversion_matrix: [0.0; 9],
                    src_transfer_function: Default::default(), dst_transfer_function: Default::default(),
                    sample_transform: [0.0; 6], load_transform: [0.0; 6],
                };
                self.externals.insert(name, self.dev().raw.create_external_texture(&desc, &planes));
                None
            }
            "shader" => {
                let desc = wgc::pipeline::ShaderModuleDescriptor { label, runtime_checks: if l.has("unchecked") { wgt::ShaderRuntimeChecks::unchecked() } else { wgt::ShaderRuntimeChecks::checked() } };
                let source = if l.has("spirv") {
                    wgc::pipeline::ShaderModuleSource::SpirV(Cow::Owned(body.split_ascii_whitespace().map(|w| number(w) as u32).collect()), Default::default())
                } else if let Some(stage) = l.key("glsl") {
                    let stage = match stage { "vertex" => naga::ShaderStage::Vertex, "fragment" => naga::ShaderStage::Fragment, _ => naga::ShaderStage::Compute };
                    let defines = l.list("defines").iter().map(|d| d.split_once(':').unwrap_or((d, ""))).map(|(k, v)| (k.to_string(), v.to_string())).collect();
                    wgc::pipeline::ShaderModuleSource::Glsl(Cow::Owned(body.to_string()), naga::front::glsl::Options { stage, defines })
                } else {
                    wgc::pipeline::ShaderModuleSource::Wgsl(Cow::Owned(body.to_string()))
                };
                let s = self.dev().raw.create_shader_module(&desc, source);
                let info = pipelines::messages(&s);
                self.shaders.insert(name, s);
                Some(info)
            }
            "layout" => {
                let entries: Vec<_> = l.words[1..].iter().map(|s| entry(s)).collect();
                self.layouts.insert(name, self.dev().raw.create_bind_group_layout(&wgc::binding_model::BindGroupLayoutDescriptor { label, entries: Cow::Owned(entries) }));
                None
            }
            "pipelinelayout" => {
                let mut groups = vec![];
                for g in &l.words[1..] { groups.push(if *g == "-" { None } else { Some(get!(self.layouts, *g)) }); }
                self.pipeline_layouts.insert(name, self.dev().raw.create_pipeline_layout(&wgc::binding_model::PipelineLayoutDescriptor { label, bind_group_layouts: Cow::Owned(groups), immediate_size: l.n("immediates", 0) }));
                None
            }
            "group" => {
                let layout = get!(self.layouts, l.word(1));
                let mut entries = vec![];
                for e in &l.words[2..] {
                    let (binding, what) = e.split_once(':').unwrap();
                    entries.push(wgc::binding_model::BindGroupEntry { binding: narrow(binding), resource: match self.resource(what) { Ok(r) => r, Err(n) => return Some(format!("no {n}")) } });
                }
                self.groups.insert(name, self.dev().raw.create_bind_group(&wgc::binding_model::BindGroupDescriptor { label, layout, entries: Cow::Owned(entries) }));
                None
            }
            "compute" | "render" | "getlayout" | "subgroup" | "cache" | "passthrough" => match self.call_pipeline(l, body) { Ok(a) => a, Err(n) => Some(format!("no {n}")) },
            "encoder" => { self.encoders.insert(name, self.dev().raw.create_command_encoder(&wgt::CommandEncoderDescriptor { label })); None }
            "finish" => {
                let e = get!(self.encoders, &name);
                self.commands.insert(l.word(1).into(), e.finish(&wgt::CommandBufferDescriptor { label }));
                None
            }
            "submit" => {
                let mut all = vec![];
                for c in &l.words { all.push(get!(self.commands, *c)); }
                Some(format!("{:?}", self.dev().queue.submit(&all)))
            }
            "writetexture" => {
                let to = match self.texture_place(l, "to") { Ok(t) => t, Err(n) => return Some(format!("no {n}")) };
                let data: Vec<u8> = vec![7; l.n("bytes", 0)];
                self.dev().queue.write_texture(to, &data, &buffer_layout(l), &args::extent(l.key("size").unwrap()));
                None
            }
            _ => self.encode(l),
        }
    }

    /// Has the back end make a buffer, and wgpu take it.
    fn adopt_buffer(&self, desc: &wgt::BufferDescriptor<wgc::Label>, l: &Line) -> Arc<wgc::resource::Buffer> {
        let d = &self.dev().raw;
        let uses = wgt::BufferUses::from_bits_retain(l.n("uses", 0));
        let hal_desc = hal::BufferDescriptor { label: None, size: desc.size, usage: uses, memory_flags: hal::MemoryFlags::empty() };
        let (raw, _) = unsafe { hal::Device::create_buffer(&*d.clone().as_hal::<hal::noop::Api>().unwrap(), &hal_desc) }.unwrap();
        let (b, e) = unsafe { d.create_buffer_from_hal(Box::new(raw), desc) };
        if let Some(e) = e { d.handle_error(e, desc.label.as_deref(), "Device::create_buffer_from_hal"); }
        b
    }

    fn adopt_texture(&self, desc: &wgc::resource::TextureDescriptor, l: &Line) -> Arc<wgc::resource::Texture> {
        let d = &self.dev().raw;
        let hal_desc = hal::TextureDescriptor {
            label: None, size: desc.size, mip_level_count: desc.mip_level_count, sample_count: desc.sample_count, dimension: desc.dimension, format: desc.format,
            usage: wgt::TextureUses::from_bits_retain(l.n("uses", 0)), memory_flags: hal::MemoryFlags::empty(), view_formats: vec![], texture_binding_view_dimension: None,
        };
        let raw = unsafe { hal::Device::create_texture(&*d.clone().as_hal::<hal::noop::Api>().unwrap(), &hal_desc) }.unwrap();
        let (t, e) = unsafe { d.create_texture_from_hal(Box::new(raw), desc, wgt::TextureUses::from_bits_retain(l.n("state", 1)), l.has("whole")) };
        if let Some(e) = e { d.handle_error(e, desc.label.as_deref(), "Device::create_texture_from_hal"); }
        t
    }

    fn buffer(&self, n: &str) -> Result<Arc<wgc::resource::Buffer>, String> { self.buffers.get(n).map(|b| b.raw.clone()).ok_or(n.into()) }

    fn texture_place(&self, l: &Line, k: &str) -> Result<wgt::TexelCopyTextureInfo<Arc<wgc::resource::Texture>>, String> {
        let n = l.key(k).unwrap();
        Ok(wgt::TexelCopyTextureInfo {
            texture: self.textures.get(n).cloned().ok_or(n)?,
            mip_level: l.n(&format!("{k}mip"), 0),
            origin: l.key(&format!("{k}at")).map_or(wgt::Origin3d::ZERO, args::origin),
            aspect: l.key(&format!("{k}aspect")).map_or(wgt::TextureAspect::All, args::aspect),
        })
    }

    fn resource(&self, s: &str) -> Result<wgc::binding_model::BindingResource<'static>, String> {
        use wgc::binding_model::{BindingResource as Br, BufferBinding};
        // name, name@offset or name@offset+size; [a;b] for an array
        let (is_array, inner) = match s.strip_prefix('[') { Some(x) => (true, x.trim_end_matches(']')), None => (false, s) };
        let parts: Vec<&str> = inner.split(';').filter(|p| !p.is_empty()).collect();
        let first = parts.first().map_or("", |p| p.split('@').next().unwrap());
        if self.buffers.contains_key(first) {
            let mut all = vec![];
            for p in parts {
                let (n, at) = p.split_once('@').unwrap_or((p, "0"));
                let (offset, size) = span(at);
                all.push(BufferBinding { buffer: self.buffer(n)?, offset, size });
            }
            return Ok(if is_array { Br::BufferArray(Cow::Owned(all)) } else { Br::Buffer(all.remove(0)) });
        }
        if self.samplers.contains_key(first) {
            let mut all: Vec<Arc<_>> = parts.iter().map(|p| self.samplers.get(*p).cloned().ok_or(p.split('@').next().unwrap().to_string())).collect::<Result<_, _>>()?;
            return Ok(if is_array { Br::SamplerArray(Cow::Owned(all)) } else { Br::Sampler(all.remove(0)) });
        }
        if let Some(e) = self.externals.get(first) { return Ok(Br::ExternalTexture(e.clone())); }
        if self.tlases.contains_key(first) {
            let mut all: Vec<Arc<_>> = parts.iter().map(|p| self.tlases.get(*p).cloned().ok_or(p.to_string())).collect::<Result<_, _>>()?;
            return Ok(if is_array { Br::AccelerationStructureArray(Cow::Owned(all)) } else { Br::AccelerationStructure(all.remove(0)) });
        }
        let mut all: Vec<Arc<_>> = parts.iter().map(|p| self.views.get(*p).cloned().ok_or(p.split('@').next().unwrap().to_string())).collect::<Result<_, _>>()?;
        Ok(if is_array { Br::TextureViewArray(Cow::Owned(all)) } else { Br::TextureView(all.remove(0)) })
    }

    fn transitions(&self, l: &Line) -> Result<Vec<wgt::BufferTransition<Arc<wgc::resource::Buffer>>>, String> {
        l.list("buffers").into_iter().map(|p| { let (n, u) = p.split_once(':').unwrap(); Ok(wgt::BufferTransition { buffer: self.buffer(n)?, state: args::buffer_uses(u) }) }).collect()
    }

    /// name:uses or name:uses:mip+count:layer+count
    fn texture_transition(s: &str) -> (&str, Option<wgt::TextureSelector>, wgt::TextureUses) {
        let p: Vec<&str> = s.split(':').collect();
        let selector = if p.len() > 2 { let (m, mc) = span::<u32>(p[2]); let (a, ac) = span::<u32>(p[3]); Some(wgt::TextureSelector { mips: m..m + mc.unwrap(), layers: a..a + ac.unwrap() }) } else { None };
        (p[0], selector, args::texture_uses(p[1]))
    }

    /// `E.op`, what an encoder or a pass is told.
    fn encode(&mut self, l: &Line) -> Option<String> {
        if let Some(answer) = self.call_render(l).or_else(|| self.call_rays(l)) { return answer; }
        let (who, op) = l.op.split_once('.').unwrap_or_else(|| panic!("no call {}", l.op));
        macro_rules! ok { ($e:expr) => { match $e { Ok(x) => x, Err(n) => return Some(format!("no {n}")) } }; }
        if let Some(e) = self.encoders.get(who).cloned() {
            match op {
                "copybb" => e.copy_buffer_to_buffer(ok!(self.buffer(l.word(0))), l.num(1), ok!(self.buffer(l.word(2))), l.num(3), l.words.get(4).map(|s| number(s))),
                "copybt" => e.copy_buffer_to_texture(&wgt::TexelCopyBufferInfo { buffer: ok!(self.buffer(l.key("from").unwrap())), layout: buffer_layout(l) }, &ok!(self.texture_place(l, "to")), &args::extent(l.key("size").unwrap())),
                "copytb" => e.copy_texture_to_buffer(&ok!(self.texture_place(l, "from")), &wgt::TexelCopyBufferInfo { buffer: ok!(self.buffer(l.key("to").unwrap())), layout: buffer_layout(l) }, &args::extent(l.key("size").unwrap())),
                "copytt" => e.copy_texture_to_texture(&ok!(self.texture_place(l, "from")), &ok!(self.texture_place(l, "to")), &args::extent(l.key("size").unwrap())),
                "clearb" => { let (offset, size) = span(l.words.get(1).copied().unwrap_or("0")); e.clear_buffer(ok!(self.buffer(l.word(0))), offset, size) }
                "cleart" => {
                    let (m, a) = (span(l.key("mips").unwrap_or("0")), span(l.key("layers").unwrap_or("0")));
                    let t = get!(self.textures, l.word(0));
                    e.clear_texture(t, &wgt::ImageSubresourceRange { aspect: l.key("aspect").map_or(wgt::TextureAspect::All, args::aspect), base_mip_level: m.0, mip_level_count: m.1, base_array_layer: a.0, array_layer_count: a.1 })
                }
                "timestamp" => e.write_timestamp(get!(self.query_sets, l.word(0)), narrow(l.word(1))),
                "resolve" => e.resolve_query_set(get!(self.query_sets, l.word(0)), narrow(l.word(1)), narrow(l.word(2)), ok!(self.buffer(l.word(3))), l.num(4)),
                "push" => e.push_debug_group(l.word(0)),
                "pop" => e.pop_debug_group(),
                "marker" => e.insert_debug_marker(l.word(0)),
                "transition" if self.traces.is_some() => (),
                "transition" => {
                    let b = ok!(self.transitions(l));
                    let mut t = vec![];
                    for x in l.list("textures") { let (n, selector, state) = Self::texture_transition(x); t.push(wgt::TextureTransition { texture: get!(self.textures, n), selector, state }); }
                    e.transition_resources(b.into_iter(), t.into_iter())
                }
                "compute" => {
                    // q:begin:end, with - for none
                    let timestamp_writes = match l.key("ts") {
                        Some(s) => { let p: Vec<&str> = s.split(':').collect(); let one = |s: &str| if s == "-" { None } else { Some(narrow(s)) }; Some(wgc::command::PassTimestampWrites { query_set: get!(self.query_sets, p[0]), beginning_of_pass_write_index: one(p[1]), end_of_pass_write_index: one(p[2]) }) }
                        None => None,
                    };
                    let p = e.begin_compute_pass(&wgc::command::ComputePassDescriptor { label: l.label(), timestamp_writes });
                    self.passes.insert(l.word(0).into(), p);
                }
                _ => panic!("no call {op}"),
            }
            return None;
        }
        let Some(mut p) = self.passes.remove(who) else { return Some(format!("no {who}")) };
        let answer = self.in_pass(&mut p, op, l);
        self.passes.insert(who.into(), p);
        answer
    }

    fn in_pass(&mut self, p: &mut wgc::command::ComputePass, op: &str, l: &Line) -> Option<String> {
        macro_rules! ok { ($e:expr) => { match $e { Ok(x) => x, Err(n) => return Some(format!("no {n}")) } }; }
        match op {
            "pipeline" => p.set_pipeline(get!(self.compute, l.word(0))),
            "group" => {
                let g = if l.word(1) == "-" { None } else { Some(get!(self.groups, l.word(1))) };
                let offsets: Vec<u32> = l.words[2..].iter().map(|s| narrow(s)).collect();
                p.set_bind_group(narrow(l.word(0)), g, &offsets)
            }
            "immediates" => { let data: Vec<u8> = (0..l.num(1)).map(|i| i as u8 + 1).collect(); p.set_immediates(narrow(l.word(0)), &data) }
            "dispatch" => p.dispatch_workgroups(narrow(l.word(0)), narrow(l.word(1)), narrow(l.word(2))),
            "indirect" => p.dispatch_workgroups_indirect(ok!(self.buffer(l.word(0))), l.num(1)),
            "push" => p.push_debug_group(l.word(0), 0),
            "pop" => p.pop_debug_group(),
            "marker" => p.insert_debug_marker(l.word(0), 0),
            "timestamp" => p.write_timestamp(get!(self.query_sets, l.word(0)), narrow(l.word(1))),
            "begin" => p.begin_pipeline_statistics_query(get!(self.query_sets, l.word(0)), narrow(l.word(1))),
            "stop" => p.end_pipeline_statistics_query(),
            "transition" => {
                let b = ok!(self.transitions(l));
                let mut t = vec![];
                for x in l.list("views") { let (n, selector, state) = Self::texture_transition(x); t.push(wgt::TextureTransition { texture: get!(self.views, n), selector, state }); }
                p.transition_resources(b.into_iter(), t.into_iter())
            }
            "end" => p.end(),
            _ => panic!("no call {op}"),
        }
        None
    }
}

fn buffer_layout(l: &Line) -> wgt::TexelCopyBufferLayout {
    wgt::TexelCopyBufferLayout { offset: l.n("offset", 0), bytes_per_row: l.opt("row"), rows_per_image: l.opt("rows") }
}

/// binding:STAGES:type[:more][*count]
fn entry(s: &str) -> wgt::BindGroupLayoutEntry {
    let (s, count) = match s.split_once('*') { Some((a, n)) => (a, std::num::NonZeroU32::new(narrow(n))), None => (s, None) };
    let p: Vec<&str> = s.split(':').collect();
    let more = &p[3..];
    let has = |w: &str| more.contains(&w);
    let min = more.iter().find_map(|m| m.strip_prefix("min")).and_then(|n| std::num::NonZeroU64::new(number(n)));
    let buffer = |ty| wgt::BindingType::Buffer { ty, has_dynamic_offset: has("dynamic"), min_binding_size: min };
    let dimension = || more.iter().find_map(|m| if m.starts_with('D') || m.starts_with('C') { Some(args::view_dimension(m)) } else { None }).unwrap_or(wgt::TextureViewDimension::D2);
    let ty = match p[2] {
        "uniform" => buffer(wgt::BufferBindingType::Uniform),
        "storage" => buffer(wgt::BufferBindingType::Storage { read_only: false }),
        "readonly" => buffer(wgt::BufferBindingType::Storage { read_only: true }),
        "sampler" => wgt::BindingType::Sampler(match more.first() { Some(&"nonfiltering") => wgt::SamplerBindingType::NonFiltering, Some(&"comparison") => wgt::SamplerBindingType::Comparison, _ => wgt::SamplerBindingType::Filtering }),
        "texture" => wgt::BindingType::Texture {
            sample_type: match more.first() { Some(&"unfilterable") => wgt::TextureSampleType::Float { filterable: false }, Some(&"depth") => wgt::TextureSampleType::Depth, Some(&"sint") => wgt::TextureSampleType::Sint, Some(&"uint") => wgt::TextureSampleType::Uint, _ => wgt::TextureSampleType::Float { filterable: true } },
            view_dimension: dimension(), multisampled: has("ms"),
        },
        "image" => wgt::BindingType::StorageTexture {
            access: match more[0] { "read" => wgt::StorageTextureAccess::ReadOnly, "readwrite" => wgt::StorageTextureAccess::ReadWrite, "atomic" => wgt::StorageTextureAccess::Atomic, _ => wgt::StorageTextureAccess::WriteOnly },
            format: args::format(more[1]), view_dimension: dimension(),
        },
        "tlas" => wgt::BindingType::AccelerationStructure { vertex_return: has("vertex") },
        "external" => wgt::BindingType::ExternalTexture,
        t => panic!("no binding type {t}"),
    };
    wgt::BindGroupLayoutEntry { binding: narrow(p[0]), visibility: args::stages(p[1]), ty, count }
}

fn limits_text(l: &wgt::Limits) -> String {
    let all = serde_json::to_value(l).unwrap();
    all.as_object().unwrap().iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ")
}
