//! `cases SHADERS DIR` writes DIR/cases.txt, many pipelines made of the shaders in SHADERS, and DIR/expected.txt, what
//! wgpu-core says of each. `bgpu-core-parity validation DIR` must answer the same.
//!
//! Each line of cases.txt is one of:
//!
//! - `entry FILE STAGE NAME`: the next entry point, counted from 0. Its overrides without a value get one: number I is
//!   I + 1.
//! - `layout IMMEDIATE GROUPS` followed by an `e` line for each entry: the next pipeline layout.
//! - `case LAYOUT TOPOLOGY LIMITS INPUTS STAGE...`: a pipeline. LAYOUT is a number, or `-` to derive it. LIMITS is
//!   `NAME=VALUE` for those that are not as in [`base_limits`]. INPUTS are vertex attributes, `LOCATION=FORMAT`. A STAGE is
//!   the number of an entry point, with `d` for dual-source blending and `z` for a depth attachment.
//! - `color ENTRY LOCATION FORMAT SRC DST`: an output of a fragment shader to a target, with blend factors.

use naga::{front::wgsl, ShaderStage};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    fmt::Write as _,
    fs,
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
    process::ExitCode,
    sync::Arc,
};
use wgpu_core::{
    binding_model as bm,
    device::Device,
    instance::Instance,
    pipeline as pipe,
    validation::{self as val, ShaderStageForValidation as Stage},
};
use wgt::{error::WebGpuError, BindGroupLayoutEntry, BindingType, Limits, PrimitiveTopology};

const FORMATS: &[&str] = &[
    "r8unorm",
    "r8snorm",
    "r8uint",
    "r8sint",
    "r16uint",
    "r16sint",
    "r16unorm",
    "r16snorm",
    "r16float",
    "rg8unorm",
    "rg8snorm",
    "rg8uint",
    "rg8sint",
    "r32uint",
    "r32sint",
    "r32float",
    "rg16uint",
    "rg16sint",
    "rg16unorm",
    "rg16snorm",
    "rg16float",
    "rgba8unorm",
    "rgba8unorm-srgb",
    "rgba8snorm",
    "rgba8uint",
    "rgba8sint",
    "bgra8unorm",
    "bgra8unorm-srgb",
    "rgb10a2uint",
    "rgb10a2unorm",
    "rg11b10ufloat",
    "r64uint",
    "rg32uint",
    "rg32sint",
    "rg32float",
    "rgba16uint",
    "rgba16sint",
    "rgba16unorm",
    "rgba16snorm",
    "rgba16float",
    "rgba32uint",
    "rgba32sint",
    "rgba32float",
    "rgb9e5ufloat",
    "bc1-rgba-unorm",
    "bc1-rgba-unorm-srgb",
    "bc2-rgba-unorm",
    "bc2-rgba-unorm-srgb",
    "bc3-rgba-unorm",
    "bc3-rgba-unorm-srgb",
    "bc4-r-unorm",
    "bc4-r-snorm",
    "bc5-rg-unorm",
    "bc5-rg-snorm",
    "bc6h-rgb-ufloat",
    "bc6h-rgb-float",
    "bc7-rgba-unorm",
    "bc7-rgba-unorm-srgb",
    "etc2-rgb8unorm",
    "etc2-rgb8unorm-srgb",
    "etc2-rgb8a1unorm",
    "etc2-rgb8a1unorm-srgb",
    "etc2-rgba8unorm",
    "etc2-rgba8unorm-srgb",
    "eac-r11unorm",
    "eac-r11snorm",
    "eac-rg11unorm",
    "eac-rg11snorm",
    "astc-4x4-unorm",
    "astc-12x12-unorm-srgb",
];

pub const VERTEX_FORMATS: &[&str] = &[
    "uint8",
    "uint8x2",
    "uint8x4",
    "sint8",
    "sint8x2",
    "sint8x4",
    "unorm8",
    "unorm8x2",
    "unorm8x4",
    "snorm8",
    "snorm8x2",
    "snorm8x4",
    "uint16",
    "uint16x2",
    "uint16x4",
    "sint16",
    "sint16x2",
    "sint16x4",
    "unorm16",
    "unorm16x2",
    "unorm16x4",
    "snorm16",
    "snorm16x2",
    "snorm16x4",
    "float16",
    "float16x2",
    "float16x4",
    "float32",
    "float32x2",
    "float32x3",
    "float32x4",
    "uint32",
    "uint32x2",
    "uint32x3",
    "uint32x4",
    "sint32",
    "sint32x2",
    "sint32x3",
    "sint32x4",
    "float64",
    "float64x2",
    "float64x3",
    "float64x4",
    "unorm10-10-10-2",
    "unorm8x4-bgra",
    "snorm10-10-10-2",
];

pub fn formats() -> &'static [&'static str] {
    FORMATS
}

const TOPOLOGIES: [PrimitiveTopology; 5] = [
    PrimitiveTopology::PointList,
    PrimitiveTopology::LineList,
    PrimitiveTopology::LineStrip,
    PrimitiveTopology::TriangleList,
    PrimitiveTopology::TriangleStrip,
];
const TRIANGLE_LIST: usize = 3;

struct Entry {
    file: String,
    stage: ShaderStage,
    name: String,
    module: naga::Module,
    info: naga::valid::ModuleInfo,
    constants: naga::back::PipelineConstants,
    /// Formats that targets for its outputs can have.
    targets: Vec<(u32, &'static str)>,
    /// What it takes from vertex buffers.
    attributes: Vec<(u32, &'static str)>,
    immediate_size: u32,
}

#[derive(Clone)]
struct Case {
    layout: Option<usize>,
    topology: usize,
    limits: Vec<(&'static str, u32)>,
    inputs: Vec<(u32, &'static str)>,
    /// Entry point, dual-source blending, depth attachment.
    stages: Vec<(usize, bool, bool)>,
}

type Groups = Vec<Vec<BindGroupLayoutEntry>>;

struct Layout {
    raw: Arc<bm::PipelineLayout>,
    groups: Groups,
}

/// Enough for every shader, except that locations are as in WebGPU.
pub fn base_limits() -> Limits {
    Limits {
        max_bind_groups: 8,
        max_color_attachments: 8,
        max_inter_stage_shader_variables: 28,
        ..Limits::unlimited()
    }
}

/// The limits that a stage is checked against.
fn limit<'a>(l: &'a mut Limits, name: &str) -> &'a mut u32 {
    match name {
        "max_bind_groups" => &mut l.max_bind_groups,
        "max_inter_stage_shader_variables" => &mut l.max_inter_stage_shader_variables,
        "max_color_attachments" => &mut l.max_color_attachments,
        "max_compute_workgroup_storage_size" => &mut l.max_compute_workgroup_storage_size,
        "max_compute_invocations_per_workgroup" => &mut l.max_compute_invocations_per_workgroup,
        "max_compute_workgroup_size_x" => &mut l.max_compute_workgroup_size_x,
        "max_compute_workgroup_size_y" => &mut l.max_compute_workgroup_size_y,
        "max_compute_workgroup_size_z" => &mut l.max_compute_workgroup_size_z,
        "max_task_invocations_per_workgroup" => &mut l.max_task_invocations_per_workgroup,
        "max_task_invocations_per_dimension" => &mut l.max_task_invocations_per_dimension,
        "max_mesh_invocations_per_workgroup" => &mut l.max_mesh_invocations_per_workgroup,
        "max_mesh_invocations_per_dimension" => &mut l.max_mesh_invocations_per_dimension,
        "max_task_payload_size" => &mut l.max_task_payload_size,
        "max_mesh_output_vertices" => &mut l.max_mesh_output_vertices,
        "max_mesh_output_primitives" => &mut l.max_mesh_output_primitives,
        _ => unreachable!("{name}"),
    }
}

const RENDER_LIMITS: &[(&str, &[u32])] = &[
    ("max_bind_groups", &[1, 2]),
    ("max_inter_stage_shader_variables", &[1, 2, 3, 4, 6]),
    ("max_color_attachments", &[0, 1, 2]),
];
const COMPUTE_LIMITS: &[(&str, &[u32])] = &[
    ("max_bind_groups", &[1, 2]),
    (
        "max_compute_workgroup_storage_size",
        &[0, 4, 15, 16, 64, 1024],
    ),
    ("max_compute_invocations_per_workgroup", &[0, 1, 2, 32, 63]),
    ("max_compute_workgroup_size_x", &[0, 1, 2]),
    ("max_compute_workgroup_size_y", &[0, 1]),
    ("max_compute_workgroup_size_z", &[0, 1]),
];
const MESH_LIMITS: &[(&str, &[u32])] = &[
    ("max_inter_stage_shader_variables", &[1, 2]),
    ("max_color_attachments", &[0]),
    ("max_compute_workgroup_storage_size", &[0, 16]),
    ("max_task_invocations_per_workgroup", &[0, 1]),
    ("max_task_invocations_per_dimension", &[0, 1]),
    ("max_mesh_invocations_per_workgroup", &[0, 1]),
    ("max_mesh_invocations_per_dimension", &[0, 1]),
    ("max_task_payload_size", &[0, 4, 16]),
    ("max_mesh_output_vertices", &[0, 1, 3]),
    ("max_mesh_output_primitives", &[0, 1]),
];

fn device() -> Arc<Device> {
    let mut desc = wgt::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgt::Backends::NOOP;
    desc.backend_options.noop.enable = true;
    let instance = Instance::new("oracle", desc, None);
    let adapter = instance
        .enumerate_adapters(wgt::Backends::NOOP, false)
        .remove(0);
    let desc = wgt::DeviceDescriptor {
        // With it, formats can do what the adapter says, and the noop one says they can do nothing.
        required_features: wgt::Features::all()
            - wgt::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES,
        required_limits: base_limits(),
        // SAFETY: nothing runs.
        experimental_features: unsafe { wgt::ExperimentalFeatures::enabled() },
        ..Default::default()
    };
    adapter
        .request_device(&desc)
        .expect("a device with everything")
        .0
}

fn attributes(m: &naga::Module, f: &naga::Function) -> Vec<(u32, &'static str)> {
    let mut out = Vec::new();
    let mut add = |binding: &Option<naga::Binding>, ty| {
        let Some(naga::Binding::Location { location, .. }) = *binding else {
            return;
        };
        let (n, s): (u32, naga::Scalar) = match m.types[ty].inner {
            naga::TypeInner::Scalar(s) => (1, s),
            naga::TypeInner::Vector { size, scalar } => (size as u32, scalar),
            _ => return,
        };
        let formats = match (s.kind, s.width) {
            (naga::ScalarKind::Float, 8) => ["float64", "float64x2", "float64x3", "float64x4"],
            (naga::ScalarKind::Float, _) => ["float32", "float32x2", "float32x3", "float32x4"],
            (naga::ScalarKind::Uint, _) => ["uint32", "uint32x2", "uint32x3", "uint32x4"],
            _ => ["sint32", "sint32x2", "sint32x3", "sint32x4"],
        };
        out.push((location, formats[n as usize - 1]));
    };
    for a in &f.arguments {
        if let naga::TypeInner::Struct { ref members, .. } = m.types[a.ty].inner {
            members.iter().for_each(|x| add(&x.binding, x.ty));
        } else {
            add(&a.binding, a.ty);
        }
    }
    out
}

fn targets(m: &naga::Module, f: &naga::Function) -> Vec<(u32, &'static str)> {
    let mut out = Vec::new();
    let mut add = |binding: &Option<naga::Binding>, ty| {
        let Some(naga::Binding::Location { location, .. }) = *binding else {
            return;
        };
        let (n, s): (u32, naga::Scalar) = match m.types[ty].inner {
            naga::TypeInner::Scalar(s) => (1, s),
            naga::TypeInner::Vector { size, scalar } => (size as u32, scalar),
            _ => return,
        };
        let formats = match s.kind {
            naga::ScalarKind::Float => ["r8unorm", "rg8unorm", "rg11b10ufloat", "rgba8unorm"],
            naga::ScalarKind::Uint => ["r8uint", "rg8uint", "rg8uint", "rgba8uint"],
            _ => ["r8sint", "rg8sint", "rg8sint", "rgba8sint"],
        };
        out.push((location, formats[n as usize - 1]));
    };
    if let Some(r) = &f.result {
        if let naga::TypeInner::Struct { ref members, .. } = m.types[r.ty].inner {
            members.iter().for_each(|x| add(&x.binding, x.ty));
        } else {
            add(&r.binding, r.ty);
        }
    }
    out
}

pub fn parse_name<T: serde::de::DeserializeOwned>(name: &str) -> T {
    serde_json::from_value(serde_json::Value::String(name.into())).expect(name)
}

fn name_of<T: serde::Serialize>(x: T) -> String {
    serde_json::to_value(x)
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned()
}

/// A shader's entry points, each on its own, if wgpu takes the shader.
fn load(dir: &Path, file: &str) -> Option<Vec<Entry>> {
    let source = fs::read_to_string(dir.join(file)).unwrap();
    let module = wgsl::parse_str(&source).ok()?;
    if module
        .global_variables
        .iter()
        .any(|(_, v)| v.binding.is_some_and(|b| b.group >= 8))
    {
        return None;
    }
    let caps = wgpu_core::device::features_to_naga_capabilities(
        wgt::Features::all(),
        wgt::DownlevelFlags::all(),
    );
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), caps)
        .validate(&module)
        .ok()?;
    let mut out = Vec::new();
    for e in &module.entry_points {
        let mut constants = naga::back::PipelineConstants::default();
        for (i, (_, o)) in module.overrides.iter().enumerate() {
            if o.init.is_none() {
                let key =
                    o.id.map_or_else(|| o.name.clone().unwrap(), |id| id.to_string());
                constants.insert(key, (i + 1) as f64);
            }
        }
        let point = Some((e.stage, e.name.as_str()));
        let Ok((m, info)) =
            naga::back::pipeline_constants::process_overrides(&module, &info, point, &constants)
        else {
            continue;
        };
        let (m, info) = (m.into_owned(), info.into_owned());
        let found = m
            .entry_points
            .iter()
            .position(|x| x.stage == e.stage && x.name == e.name)
            .unwrap();
        let immediate_size = m
            .global_variables
            .iter()
            .filter(|(h, v)| {
                v.space == naga::AddressSpace::Immediate
                    && !info.get_entry_point(found)[*h].is_empty()
            })
            .map(|(_, v)| m.types[v.ty].inner.size(m.to_ctx()))
            .max()
            .unwrap_or(0);
        out.push(Entry {
            file: file.into(),
            stage: e.stage,
            name: e.name.clone(),
            attributes: attributes(&m, &m.entry_points[found].function),
            targets: targets(&m, &m.entry_points[found].function),
            constants,
            module: m,
            info,
            immediate_size,
        });
    }
    Some(out)
}

fn stage_for(e: &Entry, topology: usize, dual: bool, depth: bool) -> Stage {
    match e.stage {
        ShaderStage::Vertex => Stage::Vertex {
            topology: TOPOLOGIES[topology],
            compare_function: None,
        },
        ShaderStage::Task => Stage::Task,
        ShaderStage::Mesh => Stage::Mesh,
        ShaderStage::Fragment => Stage::Fragment {
            dual_source_blending: dual,
            has_depth_attachment: depth,
        },
        ShaderStage::Compute => Stage::Compute,
        ShaderStage::RayGeneration => Stage::RayGeneration,
        ShaderStage::Miss => Stage::Miss,
        ShaderStage::AnyHit => Stage::AnyHit { triangle: true },
        ShaderStage::ClosestHit => Stage::ClosestHit { triangle: true },
    }
}

fn chain(e: &dyn std::error::Error) -> String {
    let mut out = e.to_string();
    let mut at = e.source();
    while let Some(s) = at {
        write!(out, " | {s}").unwrap();
        at = s.source();
    }
    out.replace('\n', "\\n")
}

fn entry_text(group: usize, e: &BindGroupLayoutEntry) -> String {
    let ty = match e.ty {
        BindingType::Buffer {
            ty,
            has_dynamic_offset,
            min_binding_size,
        } => {
            let kind = match ty {
                wgt::BufferBindingType::Uniform => "uniform",
                wgt::BufferBindingType::Storage { read_only: true } => "read",
                wgt::BufferBindingType::Storage { read_only: false } => "write",
            };
            let size = min_binding_size.map_or(0, |n| n.get());
            format!("buffer {kind} {} {size}", has_dynamic_offset as u8)
        }
        BindingType::Sampler(k) => format!("sampler {k:?}"),
        BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled,
        } => {
            let kind = match sample_type {
                wgt::TextureSampleType::Float { filterable: true } => "Float",
                wgt::TextureSampleType::Float { filterable: false } => "Unfilterable",
                wgt::TextureSampleType::Depth => "Depth",
                wgt::TextureSampleType::Sint => "Sint",
                wgt::TextureSampleType::Uint => "Uint",
            };
            format!("texture {kind} {view_dimension:?} {}", multisampled as u8)
        }
        BindingType::StorageTexture {
            access,
            format,
            view_dimension,
        } => {
            format!("storage {access:?} {} {view_dimension:?}", name_of(format))
        }
        BindingType::AccelerationStructure { vertex_return } => {
            format!("acceleration {}", vertex_return as u8)
        }
        BindingType::ExternalTexture => "external".into(),
    };
    let count = e.count.map_or(0, |n| n.get());
    let bits = e.visibility.bits().0;
    let bits = u64::from(bits[0]) | (u64::from(bits[1]) << 32);
    format!("e {group} {} {bits} {count} {ty}", e.binding)
}

struct Maker {
    device: Arc<Device>,
    entries: Vec<Entry>,
    modules: HashMap<String, Arc<pipe::ShaderModule>>,
    layouts: Vec<Layout>,
    by_text: HashMap<String, Option<usize>>,
    groups: HashMap<String, Arc<bm::BindGroupLayout>>,
    cases: String,
    expected: String,
    /// How many cases gave each kind of answer.
    kinds: BTreeMap<String, u32>,
    seen: HashSet<String>,
    panics: u32,
    refused_layouts: u32,
    pipelines: u32,
    /// Cases where wgpu could name more than one pair of a texture and a sampler.
    many_pairs: u32,
    other_errors: u32,
    other: BTreeMap<String, u32>,
}

impl Maker {
    /// The number of a pipeline layout, or `None` if wgpu refuses it.
    fn layout(&mut self, immediate_size: u32, groups: &Groups) -> Option<usize> {
        let mut text = format!("layout {immediate_size} {}\n", groups.len());
        for (i, g) in groups.iter().enumerate() {
            for e in g {
                writeln!(text, "{}", entry_text(i, e)).unwrap();
            }
        }
        if let Some(&known) = self.by_text.get(&text) {
            return known;
        }
        let made = self.make_layout(immediate_size, groups);
        let number = made.map(|raw| {
            self.layouts.push(Layout {
                raw,
                groups: groups.clone(),
            });
            self.cases.push_str(&text);
            self.layouts.len() - 1
        });
        self.refused_layouts += number.is_none() as u32;
        self.by_text.insert(text, number);
        number
    }

    fn make_layout(
        &mut self,
        immediate_size: u32,
        groups: &Groups,
    ) -> Option<Arc<bm::PipelineLayout>> {
        self.device
            .push_error_scope(wgt::error::ErrorFilter::Validation);
        let list: Vec<_> = groups
            .iter()
            .map(|g| {
                let key: String = g.iter().map(|e| entry_text(0, e)).collect();
                let made = self.groups.entry(key).or_insert_with(|| {
                    self.device
                        .create_bind_group_layout(&bm::BindGroupLayoutDescriptor {
                            label: None,
                            entries: Cow::Borrowed(&g[..]),
                        })
                });
                Some(made.clone())
            })
            .collect();
        let raw = self
            .device
            .create_pipeline_layout(&bm::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: Cow::Owned(list),
                immediate_size,
            });
        let error = self.device.pop_error_scope().unwrap();
        error.is_none().then_some(raw)
    }

    fn resources(&self, c: &Case, limits: &Limits) -> val::PipelineResources {
        val::PipelineResources::new(match c.layout {
            Some(i) => val::BindingLayoutSource::Provided(self.layouts[i].raw.clone()),
            None => val::BindingLayoutSource::new_derived(limits),
        })
    }

    /// Runs the stages as `StageCompiler` does.
    fn check(
        &self,
        c: &Case,
    ) -> Result<(val::PipelineResources, val::StageIo), (usize, val::StageError)> {
        let mut limits = base_limits();
        for (name, value) in &c.limits {
            *limit(&mut limits, name) = *value;
        }
        let mut io = val::StageIo::default();
        for (location, format) in &c.inputs {
            io.varyings.insert(
                *location,
                val::InterfaceVar::vertex_attribute(parse_name(format)),
            );
        }
        let mut resources = self.resources(c, &limits);
        let draws = self.entries[c.stages[0].0].stage;
        let topology = matches!(
            draws,
            ShaderStage::Vertex | ShaderStage::Task | ShaderStage::Mesh
        )
        .then_some(TOPOLOGIES[c.topology]);
        for (at, &(i, dual, depth)) in c.stages.iter().enumerate() {
            let e = &self.entries[i];
            let interface = val::Interface::new(&e.module, &e.info, limits.clone());
            let stage = stage_for(e, c.topology, dual, depth);
            io = interface
                .check_stage(&mut resources, &e.name, stage, io, topology)
                .map_err(|e| (at, e))?;
        }
        Ok((resources, io))
    }

    /// Adds a case, and answers the layout that wgpu derived if it did.
    fn case(&mut self, c: &Case) -> Option<Groups> {
        let mut text = String::from("case ");
        match c.layout {
            Some(i) => write!(text, "{i}").unwrap(),
            None => text.push('-'),
        }
        let list = |l: Vec<String>| {
            if l.is_empty() {
                "-".into()
            } else {
                l.join(",")
            }
        };
        let limits = list(c.limits.iter().map(|(n, v)| format!("{n}={v}")).collect());
        let inputs = list(c.inputs.iter().map(|(l, f)| format!("{l}={f}")).collect());
        write!(text, " {} {limits} {inputs}", c.topology).unwrap();
        for (i, dual, depth) in &c.stages {
            write!(
                text,
                " {i}{}{}",
                if *dual { "d" } else { "" },
                if *depth { "z" } else { "" }
            )
            .unwrap();
        }
        if !self.seen.insert(text.clone()) {
            return None;
        }
        // wgpu does not expect limits as low as some of these.
        let Ok(result) = catch_unwind(AssertUnwindSafe(|| self.check(c))) else {
            self.panics += 1;
            return None;
        };
        let (answer, kind, derived) = match &result {
            Ok((resources, io)) => {
                let mut answer = String::from("ok");
                let mut groups = Groups::new();
                if let val::BindingLayoutSource::Derived(maps) = &resources.layout {
                    for map in maps.iter() {
                        let mut g: Vec<_> = map.values().copied().collect();
                        g.sort_by_key(|e| e.binding);
                        groups.push(g);
                    }
                }
                for (i, g) in groups.iter().enumerate() {
                    for e in g {
                        write!(answer, "; {}", entry_text(i, e)).unwrap();
                    }
                }
                let mut sizes: Vec<_> = resources
                    .minimum_binding_sizes
                    .iter()
                    .map(|(b, n)| (b.group, b.binding, n.get()))
                    .collect();
                sizes.sort();
                write!(
                    answer,
                    "; sizes {sizes:?}; immediates {}",
                    resources.immediates.size()
                )
                .unwrap();
                match resources.immediates {
                    naga::valid::ImmediateUsage::Valid { slots, .. } => {
                        write!(answer, " {slots}").unwrap()
                    }
                    _ => answer.push_str(" too many"),
                }
                let mut varyings: Vec<_> = io.varyings.iter().collect();
                varyings.sort_by_key(|(l, _)| **l);
                for (l, v) in varyings {
                    write!(answer, "; {l} {v}").unwrap();
                }
                write!(
                    answer,
                    "; {:?} {:?} {}",
                    io.task_payload_size,
                    io.primitive_index,
                    io.ray_tracing_payload.is_some()
                )
                .unwrap();
                while groups.last().is_some_and(|g| g.is_empty()) {
                    groups.pop();
                }
                (answer, String::from("ok"), Some(groups))
            }
            Err((at, e)) => {
                let debug = format!("{e:?}");
                let mut kind: String = debug.chars().take_while(|c| c.is_alphanumeric()).collect();
                if let val::StageError::Binding(_, b) = e {
                    let inner = format!("{b:?}");
                    kind.push(' ');
                    kind.extend(inner.chars().take_while(|c| c.is_alphanumeric()));
                }
                if let val::StageError::Input { error, .. } = e {
                    let inner = format!("{error:?}");
                    kind.push(' ');
                    kind.extend(inner.chars().take_while(|c| c.is_alphanumeric()));
                }
                let mut texts = vec![chain(e)];
                if let val::StageError::Filtering { .. } = e {
                    texts = self.filtering_errors(c, *at);
                    assert!(
                        texts.contains(&chain(e)),
                        "{} is not in {texts:?}",
                        chain(e)
                    );
                    self.many_pairs += (texts.len() > 1) as u32;
                }
                let texts: Vec<_> = texts
                    .iter()
                    .map(|t| format!("stage {at} {:?}: {t}", e.webgpu_error_type()))
                    .collect();
                (texts.join(" || "), kind, None)
            }
        };
        self.cross_check(c, &result.map(|_| ()).map_err(|(_, e)| e));
        writeln!(self.cases, "{text}").unwrap();
        writeln!(self.expected, "{answer}").unwrap();
        *self.kinds.entry(kind).or_default() += 1;
        derived
    }

    /// What is wrong with each pair of a texture and a sampler. wgpu keeps them in a hash set and says only the first,
    /// so any of these is as good.
    fn filtering_errors(&self, c: &Case, at: usize) -> Vec<String> {
        let e = &self.entries[c.stages[at].0];
        let ep = e
            .module
            .entry_points
            .iter()
            .position(|p| p.name == e.name && p.stage == e.stage)
            .unwrap();
        let groups = &self.layouts[c.layout.unwrap()].groups;
        let find = |h: naga::Handle<naga::GlobalVariable>| {
            let bind = e.module.global_variables[h].binding.unwrap();
            let entry = groups[bind.group as usize]
                .iter()
                .find(|x| x.binding == bind.binding)
                .unwrap();
            (bind, entry.ty)
        };
        let mut out: Vec<String> = Vec::new();
        for key in &e.info.get_entry_point(ep).sampling_set {
            let ((texture, ty), (sampler, how)) = (find(key.image), find(key.sampler));
            let BindingType::Texture { sample_type, .. } = ty else {
                continue;
            };
            let error = match sample_type {
                _ if how != BindingType::Sampler(wgt::SamplerBindingType::Filtering) => continue,
                wgt::TextureSampleType::Float { filterable: false } => val::FilteringError::Float,
                wgt::TextureSampleType::Sint | wgt::TextureSampleType::Uint => {
                    val::FilteringError::Integer
                }
                _ => continue,
            };
            out.push(chain(&val::StageError::Filtering {
                texture,
                sampler,
                error,
            }));
        }
        out.sort();
        out
    }

    fn stage(&self, i: usize) -> pipe::ProgrammableStageDescriptor<'static> {
        let e = &self.entries[i];
        pipe::ProgrammableStageDescriptor {
            module: self.modules[&e.file].clone(),
            entry_point: Some(Cow::Owned(e.name.clone())),
            constants: e.constants.clone(),
            zero_initialize_workgroup_memory: true,
        }
    }

    /// Makes the pipeline, and requires what the device says of its stages to be what `check` found.
    fn cross_check(&mut self, c: &Case, found: &Result<(), val::StageError>) {
        let stages: Vec<_> = c.stages.iter().map(|s| self.entries[s.0].stage).collect();
        if !c.limits.is_empty() {
            return;
        }
        let layout = c.layout.map(|i| self.layouts[i].raw.clone());
        let made = if stages[0] == ShaderStage::Compute {
            let desc = pipe::ComputePipelineDescriptor {
                label: None,
                layout,
                stage: self.stage(c.stages[0].0),
                cache: None,
            };
            self.device
                .create_compute_pipeline_or_error(desc)
                .map(|_| ())
        } else if matches!(
            stages[0],
            ShaderStage::Vertex | ShaderStage::Task | ShaderStage::Mesh
        ) {
            let Some(desc) = self.render(c, layout, &stages) else {
                return;
            };
            self.device
                .create_render_pipeline_or_error(desc)
                .map(|_| ())
        } else {
            return;
        };
        self.pipelines += 1;
        match (made, found) {
            (Ok(()), Ok(())) => {}
            (Err(pipe::CreatePipelineError::Stage { error, .. }), Err(e))
                if chain(&error) == chain(e) => {}
            // It is about something else.
            (Err(pipe::CreatePipelineError::Stage { error, .. }), found) => {
                panic!("the pipeline says `{}`, not `{found:?}`", chain(&error))
            }
            (Err(e), _) => {
                self.other_errors += 1;
                *self.other.entry(chain(&e)).or_default() += 1;
            }
            (Ok(()), Err(e)) => panic!("the pipeline is made in spite of `{}`", chain(e)),
        }
    }

    fn render(
        &self,
        c: &Case,
        layout: Option<Arc<bm::PipelineLayout>>,
        stages: &[ShaderStage],
    ) -> Option<pipe::ResolvedGeneralRenderPipelineDescriptor<'static>> {
        let vertex = if stages[0] == ShaderStage::Vertex {
            let buffers = c.inputs.iter().map(|(location, format)| {
                Some(pipe::VertexBufferLayout {
                    array_stride: 32,
                    step_mode: wgt::VertexStepMode::Vertex,
                    attributes: Cow::Owned(vec![wgt::VertexAttribute {
                        format: parse_name(format),
                        offset: 0,
                        shader_location: *location,
                    }]),
                })
            });
            pipe::RenderPipelineVertexProcessor::Vertex(pipe::VertexState {
                stage: self.stage(c.stages[0].0),
                buffers: buffers.collect(),
            })
        } else {
            let at = stages.iter().position(|s| *s == ShaderStage::Mesh)?;
            let task = (at == 1).then(|| pipe::TaskState {
                stage: self.stage(c.stages[0].0),
            });
            let mesh = pipe::MeshState {
                stage: self.stage(c.stages[at].0),
            };
            pipe::RenderPipelineVertexProcessor::Mesh(task, mesh)
        };
        let last = *c.stages.last().unwrap();
        let mut fragment = None;
        if *stages.last().unwrap() == ShaderStage::Fragment {
            let mut targets = vec![None; 1];
            for (location, format) in &self.entries[last.0].targets {
                let i = *location as usize;
                targets.resize(targets.len().max(i + 1), None);
                targets[i] = Some(wgt::ColorTargetState::from(
                    parse_name::<wgt::TextureFormat>(format),
                ));
            }
            if last.1 {
                let factor = wgt::BlendFactor::Src1;
                let part = wgt::BlendComponent {
                    src_factor: factor,
                    ..Default::default()
                };
                let target = targets[0].get_or_insert(wgt::TextureFormat::Rgba8Unorm.into());
                target.blend = Some(wgt::BlendState {
                    color: part,
                    alpha: part,
                });
            }
            fragment = Some(pipe::FragmentState {
                stage: self.stage(last.0),
                targets: targets.into(),
            });
        }
        let depth = wgt::DepthStencilState {
            format: wgt::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgt::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        };
        Some(pipe::GeneralRenderPipelineDescriptor {
            label: None,
            layout,
            vertex,
            primitive: wgt::PrimitiveState {
                topology: TOPOLOGIES[c.topology],
                ..Default::default()
            },
            depth_stencil: (fragment.is_none() || last.2).then_some(depth),
            multisample: Default::default(),
            fragment,
            multiview_mask: None,
            cache: None,
        })
    }

    /// A pipeline with a derived layout, with the right one, and with each part of both changed in turn.
    fn variations(&mut self, base: &Case) {
        let derived = self.case(base);
        let first = self.entries[base.stages[0].0].stage;
        let limits = match first {
            ShaderStage::Vertex => RENDER_LIMITS,
            ShaderStage::Compute => COMPUTE_LIMITS,
            ShaderStage::Task | ShaderStage::Mesh => MESH_LIMITS,
            _ => &[],
        };
        for (name, values) in limits {
            for value in *values {
                self.case(&Case {
                    limits: vec![(name, *value)],
                    ..base.clone()
                });
            }
        }
        if !matches!(first, ShaderStage::Compute) {
            for topology in 0..TOPOLOGIES.len() {
                self.case(&Case {
                    topology,
                    ..base.clone()
                });
                let limits = vec![("max_inter_stage_shader_variables", 3)];
                self.case(&Case {
                    topology,
                    limits,
                    ..base.clone()
                });
            }
            for flags in 0..4 {
                let mut c = base.clone();
                let last = c.stages.last_mut().unwrap();
                (last.1, last.2) = (flags & 1 != 0, flags & 2 != 0);
                self.case(&c);
            }
        }
        for i in 0..base.inputs.len() {
            let mut c = base.clone();
            c.inputs.remove(i);
            self.case(&c);
            for format in [
                "float32",
                "uint8x4",
                "sint16x2",
                "unorm8x4-bgra",
                "float64x3",
            ] {
                let mut c = base.clone();
                c.inputs[i].1 = format;
                self.case(&c);
            }
        }
        let Some(groups) = derived else { return };
        let used = base
            .stages
            .iter()
            .map(|s| self.entries[s.0].immediate_size)
            .max()
            .unwrap();
        for size in [used, used.saturating_sub(4), used + 4] {
            self.provided(base, size, &groups);
        }
        for g in 0..groups.len() {
            for i in 0..groups[g].len() {
                let mut less = groups.clone();
                less[g].remove(i);
                self.provided(base, used, &less);
                for changed in alternatives(&groups[g][i]) {
                    let mut other = groups.clone();
                    other[g][i] = changed;
                    self.provided(base, used, &other);
                }
            }
        }
    }

    fn provided(&mut self, base: &Case, immediate_size: u32, groups: &Groups) {
        if let Some(layout) = self.layout(immediate_size, groups) {
            self.case(&Case {
                layout: Some(layout),
                ..base.clone()
            });
        }
    }

    fn with_stage(&self, stage: ShaderStage) -> Vec<usize> {
        (0..self.entries.len())
            .filter(|i| self.entries[*i].stage == stage)
            .collect()
    }

    fn base(&self, stages: &[usize]) -> Case {
        let mesh = stages.iter().find_map(|i| {
            let e = &self.entries[*i];
            e.module
                .entry_points
                .iter()
                .find(|p| p.name == e.name && p.stage == e.stage)?
                .mesh_info
                .clone()
        });
        let topology = match mesh.map(|m| m.topology) {
            Some(naga::MeshOutputTopology::Points) => 0,
            Some(naga::MeshOutputTopology::Lines) => 1,
            _ => TRIANGLE_LIST,
        };
        let inputs = &self.entries[stages[0]].attributes;
        Case {
            layout: None,
            topology,
            limits: vec![],
            inputs: if self.entries[stages[0]].stage == ShaderStage::Vertex {
                inputs.clone()
            } else {
                vec![]
            },
            stages: stages
                .iter()
                .map(|i| (*i, false, self.entries[*i].stage == ShaderStage::Fragment))
                .collect(),
        }
    }

    /// The outputs of every fragment shader to every format.
    fn colors(&mut self) {
        use wgt::BlendFactor::*;
        let mut done = HashSet::new();
        for i in self.with_stage(ShaderStage::Fragment) {
            for (location, var) in self.outputs(i) {
                if !done.insert(var.ty.to_string()) {
                    continue;
                }
                for format in FORMATS {
                    for (src, dst) in [
                        (One, Zero),
                        (SrcAlpha, One),
                        (Src, OneMinusSrc1Alpha),
                        (DstAlpha, SrcAlphaSaturated),
                    ] {
                        let part = wgt::BlendComponent {
                            src_factor: src,
                            dst_factor: dst,
                            operation: wgt::BlendOperation::Add,
                        };
                        let state = wgt::ColorTargetState {
                            format: parse_name(format),
                            blend: Some(wgt::BlendState {
                                color: part,
                                alpha: part,
                            }),
                            write_mask: wgt::ColorWrites::ALL,
                        };
                        let result = val::check_color_attachment_compatibility(&state, var.ty);
                        writeln!(self.cases, "color {i} {location} {format} {src:?} {dst:?}")
                            .unwrap();
                        let answer = result.map_or_else(|e| chain(&e), |()| "ok".into());
                        writeln!(self.expected, "{answer}").unwrap();
                        *self.kinds.entry("color".into()).or_default() += 1;
                    }
                }
            }
        }
    }

    /// What an entry point gives, as the next stage would see it, whatever goes before it.
    fn outputs(&self, i: usize) -> Vec<(u32, val::InterfaceVar)> {
        for v in self
            .with_stage(ShaderStage::Vertex)
            .into_iter()
            .chain(self.with_stage(ShaderStage::Mesh))
        {
            let c = self.base(&[v, i]);
            if let Ok((_, io)) = self.check(&c) {
                let mut list: Vec<_> = io.varyings.into_iter().collect();
                list.sort_by_key(|(l, _)| *l);
                return list;
            }
        }
        vec![]
    }
}

/// Other entries for the same binding: other stages, sizes and types.
fn alternatives(e: &BindGroupLayoutEntry) -> Vec<BindGroupLayoutEntry> {
    use wgt::{
        BufferBindingType as B, SamplerBindingType as S, StorageTextureAccess as A,
        TextureFormat as F, TextureSampleType as T, TextureViewDimension as D,
    };
    let mut out = Vec::new();
    for visibility in [
        wgt::ShaderStages::NONE,
        wgt::ShaderStages::FRAGMENT,
        wgt::ShaderStages::all(),
    ] {
        out.push(BindGroupLayoutEntry { visibility, ..*e });
    }
    let mut types = Vec::new();
    let size = match e.ty {
        BindingType::Buffer {
            min_binding_size, ..
        } => min_binding_size.map_or(16, |n| n.get()),
        _ => 16,
    };
    for ty in [
        B::Uniform,
        B::Storage { read_only: true },
        B::Storage { read_only: false },
    ] {
        for min in [0, size - 1, size, size + 4] {
            types.push(BindingType::Buffer {
                ty,
                has_dynamic_offset: min == size + 4,
                min_binding_size: std::num::NonZeroU64::new(min),
            });
        }
    }
    types.extend([S::Filtering, S::NonFiltering, S::Comparison].map(BindingType::Sampler));
    let (own_dimension, own_multi) = match e.ty {
        BindingType::Texture {
            view_dimension,
            multisampled,
            ..
        } => (view_dimension, multisampled),
        BindingType::StorageTexture { view_dimension, .. } => (view_dimension, false),
        _ => (D::D2, false),
    };
    for sample_type in [
        T::Float { filterable: true },
        T::Float { filterable: false },
        T::Depth,
        T::Sint,
        T::Uint,
    ] {
        for (view_dimension, multisampled) in [
            (own_dimension, own_multi),
            (own_dimension, !own_multi),
            (D::Cube, false),
            (D::D2Array, false),
            (D::D3, false),
        ] {
            types.push(BindingType::Texture {
                sample_type,
                view_dimension,
                multisampled,
            });
        }
    }
    let own_format = match e.ty {
        BindingType::StorageTexture { format, .. } => format,
        _ => F::R32Float,
    };
    for access in [A::ReadOnly, A::WriteOnly, A::ReadWrite, A::Atomic] {
        for format in [own_format, F::R32Uint, F::Rgba8Unorm] {
            types.push(BindingType::StorageTexture {
                access,
                format,
                view_dimension: own_dimension,
            });
        }
    }
    types.push(BindingType::StorageTexture {
        access: A::WriteOnly,
        format: own_format,
        view_dimension: D::D1,
    });
    types.push(BindingType::AccelerationStructure {
        vertex_return: false,
    });
    types.push(BindingType::AccelerationStructure {
        vertex_return: true,
    });
    types.push(BindingType::ExternalTexture);
    out.extend(
        types
            .into_iter()
            .map(|ty| BindGroupLayoutEntry { ty, ..*e }),
    );
    out
}

pub fn write_cases(shaders: &Path, dir: &Path) -> ExitCode {
    // Some limits make wgpu panic, which is expected.
    std::panic::set_hook(Box::new(|info| {
        if info.location().is_some_and(|l| {
            l.file().contains("src\\pipelines.rs") || l.file().contains("src/pipelines.rs")
        }) {
            eprintln!("{info}");
            std::process::exit(1);
        }
    }));
    let device = device();
    let mut names: Vec<String> = fs::read_dir(shaders)
        .expect("a readable directory")
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".wgsl"))
        .collect();
    names.sort();
    let (mut entries, mut modules, mut refused) = (Vec::new(), HashMap::new(), 0);
    for file in &names {
        let Some(own) = load(shaders, file) else {
            refused += 1;
            continue;
        };
        let source = fs::read_to_string(shaders.join(file)).unwrap();
        let desc = pipe::ShaderModuleDescriptor {
            label: None,
            runtime_checks: Default::default(),
        };
        modules.insert(
            file.clone(),
            device.create_shader_module(&desc, pipe::ShaderModuleSource::Wgsl(source.into())),
        );
        entries.extend(own);
    }
    let mut m = Maker {
        device,
        entries,
        modules,
        layouts: vec![],
        by_text: HashMap::new(),
        groups: HashMap::new(),
        cases: String::new(),
        expected: String::new(),
        kinds: BTreeMap::new(),
        seen: HashSet::new(),
        panics: 0,
        refused_layouts: 0,
        pipelines: 0,
        many_pairs: 0,
        other_errors: 0,
        other: BTreeMap::new(),
    };
    for e in &m.entries {
        writeln!(m.cases, "entry {} {:?} {}", e.file, e.stage, e.name).unwrap();
    }
    use ShaderStage::*;
    let [vertex, task, mesh, fragment] = [Vertex, Task, Mesh, Fragment].map(|s| m.with_stage(s));
    let mut alone = 0;
    let same = |m: &Maker, a: usize, b: usize| m.entries[a].file == m.entries[b].file;
    for i in 0..m.entries.len() {
        if matches!(
            m.entries[i].stage,
            Compute | RayGeneration | Miss | AnyHit | ClosestHit | Vertex | Mesh | Task
        ) {
            m.variations(&m.base(&[i]));
        }
    }
    // Each fragment shader after the first vertex or mesh shader that fits it, in depth.
    for &f in &fragment {
        let fits = |v: &&usize| m.check(&m.base(&[**v, f])).is_ok();
        if let Some(&v) = vertex.iter().find(fits).or_else(|| mesh.iter().find(fits)) {
            m.variations(&m.base(&[v, f]));
        } else {
            alone += 1;
        }
    }
    // Every vertex shader with every fragment shader, those of one file in depth.
    for &v in vertex.iter().chain(&mesh) {
        for &f in &fragment {
            let c = m.base(&[v, f]);
            if same(&m, v, f) {
                m.variations(&c);
            } else {
                m.case(&c);
            }
        }
    }
    for &t in &task {
        for &me in &mesh {
            m.variations(&m.base(&[t, me]));
            for &f in &fragment {
                m.case(&m.base(&[t, me, f]));
            }
        }
    }
    let rays: Vec<_> = [RayGeneration, Miss, ClosestHit, AnyHit]
        .map(|s| m.with_stage(s))
        .into();
    for &a in &rays[0] {
        for &b in rays[1].iter().chain(&rays[2]).chain(&rays[3]) {
            m.variations(&m.base(&[a, b]));
            for &c in rays[2].iter().chain(&rays[3]) {
                m.case(&m.base(&[a, b, c]));
            }
        }
    }
    m.colors();
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("cases.txt"), &m.cases).unwrap();
    fs::write(dir.join("expected.txt"), &m.expected).unwrap();
    println!(
        "{} cases with {} entry points of {} shaders ({refused} that wgpu refuses) and {} layouts ({} that wgpu refuses)",
        m.expected.lines().count(), m.entries.len(), names.len() - refused, m.layouts.len(), m.refused_layouts,
    );
    println!(
        "{} real pipelines agree, {} more are wrong for another reason, {} cases left out because wgpu panics",
        m.pipelines - m.other_errors, m.other_errors, m.panics,
    );
    println!(
        "{} cases have several wrong pairs of a texture and a sampler",
        m.many_pairs
    );
    println!("{alone} fragment shaders have no vertex or mesh shader that fits");
    for (kind, n) in &m.other {
        println!("  {n:7} other: {kind}");
    }
    for (kind, n) in &m.kinds {
        println!("  {n:7} {kind}");
    }
    ExitCode::SUCCESS
}

/// Requires each line of DIR/found.txt to be what wgpu says, or one of what it could say, separated by ` || `.
pub fn compare(dir: &Path) -> ExitCode {
    let read = |name: &str| fs::read_to_string(dir.join(name)).expect(name);
    let (cases, expected, found) = (read("cases.txt"), read("expected.txt"), read("found.txt"));
    let cases: Vec<_> = cases
        .lines()
        .filter(|l| l.starts_with("case ") || l.starts_with("color "))
        .collect();
    let (expected, found): (Vec<_>, Vec<_>) = (expected.lines().collect(), found.lines().collect());
    if expected.is_empty() || cases.len() != expected.len() || found.len() != expected.len() {
        println!(
            "validation: {} answers to {} cases",
            found.len(),
            expected.len()
        );
        return ExitCode::FAILURE;
    }
    let mut bad = 0;
    for ((case, a), b) in cases.iter().zip(&expected).zip(&found) {
        if !a.split(" || ").any(|a| a == *b) {
            bad += 1;
            if bad <= 10 {
                println!("{case}\n  wgpu: {a}\n  bgpu: {b}");
            }
        }
    }
    println!(
        "validation: {} of {} cases are the same",
        expected.len() - bad,
        expected.len()
    );
    ExitCode::from((bad > 0) as u8)
}
