//! Times wgpu-core over the back end that does nothing, at the same work as `bgpu-core-parity bench-calls`. Each figure is
//! that of the fastest of some rounds.
use std::borrow::Cow;
use std::sync::Arc;
use std::time::Instant;
use wgpu_core as wgc;
use wgpu_types as wgt;

pub mod rays;
pub mod render;
pub mod spread;

const ROUNDS: u32 = 5;

fn best(name: &str, count: u64, mut round: impl FnMut() -> u64) {
    let least = (0..ROUNDS).map(|_| round()).min().unwrap();
    println!("{name}: {} ms, {} ns each", least / 1_000_000, least / count);
}

fn time(f: impl FnOnce()) -> u64 {
    let start = Instant::now();
    f();
    start.elapsed().as_nanos() as u64
}

fn open() -> (Arc<wgc::device::Device>, Arc<wgc::device::queue::Queue>) { open_with(&Default::default()) }

fn open_with(device: &wgc::device::DeviceDescriptor) -> (Arc<wgc::device::Device>, Arc<wgc::device::queue::Queue>) {
    let backend_options = wgt::BackendOptions { noop: wgt::NoopBackendOptions { enable: true, ..Default::default() }, ..Default::default() };
    let desc = wgt::InstanceDescriptor { backends: wgt::Backends::NOOP, flags: wgt::InstanceFlags::VALIDATION_INDIRECT_CALL, memory_budget_thresholds: Default::default(), backend_options, display: None };
    let adapter = wgc::instance::Instance::new("bench", desc, None).request_adapter(&Default::default(), wgt::Backends::all()).unwrap();
    adapter.request_device(device).unwrap()
}

type Buffer = Arc<wgc::resource::Buffer>;

fn buffer(d: &Arc<wgc::device::Device>, size: u64, usage: wgt::BufferUsages) -> Buffer {
    d.create_buffer(&wgt::BufferDescriptor { label: None, size, usage, mapped_at_creation: false })
}

fn entry(binding: u32, ty: wgt::BufferBindingType) -> wgt::BindGroupLayoutEntry {
    wgt::BindGroupLayoutEntry { binding, visibility: wgt::ShaderStages::COMPUTE, ty: wgt::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None }, count: None }
}

fn group(d: &Arc<wgc::device::Device>, layout: &Arc<wgc::binding_model::BindGroupLayout>, all: &[&Buffer]) -> Arc<wgc::binding_model::BindGroup> {
    let entries: Vec<_> = all.iter().enumerate().map(|(i, b)| wgc::binding_model::BindGroupEntry { binding: i as u32, resource: wgc::binding_model::BindingResource::Buffer(wgc::binding_model::BufferBinding { buffer: (*b).clone(), offset: 0, size: None }) }).collect();
    d.create_bind_group(&wgc::binding_model::BindGroupDescriptor { label: None, layout: layout.clone(), entries: Cow::Owned(entries) })
}

pub fn all() {
    resources();
    compute();
    submissions();
    render::render(false);
    rays::rays();
    spread::textures();
}

fn resources() {
    let (d, _q) = open();
    let usage = wgt::BufferUsages::STORAGE | wgt::BufferUsages::COPY_DST;
    best("1,000,000 buffers, 1,000 at a time, made", 1_000_000, || {
        let mut ns = 0;
        for _ in 0..1000 {
            let mut all = Vec::with_capacity(1000);
            ns += time(|| for _ in 0..1000 { all.push(buffer(&d, 64, usage)); });
        }
        ns
    });
    best("the same, made and dropped", 1_000_000, || time(|| for _ in 0..1000 { let _all: Vec<_> = (0..1000).map(|_| buffer(&d, 64, usage)).collect(); }));
    let desc = wgt::TextureDescriptor {
        label: None, size: wgt::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgt::TextureDimension::D2,
        format: wgt::TextureFormat::Rgba8Unorm, usage: wgt::TextureUsages::TEXTURE_BINDING | wgt::TextureUsages::COPY_DST, view_formats: vec![], texture_binding_view_dimension: None,
    };
    best("200,000 textures with a view, made and dropped", 200_000, || time(|| for _ in 0..200 {
        let _all: Vec<_> = (0..1000).map(|_| { let t = d.create_texture(&desc); let v = t.create_view(&Default::default()); (t, v) }).collect();
    }));
    let layout = d.create_bind_group_layout(&wgc::binding_model::BindGroupLayoutDescriptor { label: None, entries: Cow::Owned(vec![entry(0, wgt::BufferBindingType::Storage { read_only: false }), entry(1, wgt::BufferBindingType::Storage { read_only: true }), entry(2, wgt::BufferBindingType::Uniform)]) });
    let (a, b, c) = (buffer(&d, 64, usage), buffer(&d, 64, usage), buffer(&d, 64, wgt::BufferUsages::UNIFORM));
    best("200,000 bind groups of three buffers, made and dropped", 200_000, || time(|| for _ in 0..200 { let _all: Vec<_> = (0..1000).map(|_| group(&d, &layout, &[&a, &b, &c])).collect(); }));
}

const DISPATCHES: u64 = 100_000;

fn compute() {
    let (d, q) = open();
    let source = "@group(0) @binding(0) var<storage, read_write> a: array<u32>; @group(0) @binding(1) var<storage, read> b: array<u32>; @compute @workgroup_size(1) fn main() { a[0] = b[0]; }";
    let module = d.create_shader_module(&wgc::pipeline::ShaderModuleDescriptor { label: None, runtime_checks: Default::default() }, wgc::pipeline::ShaderModuleSource::Wgsl(Cow::Borrowed(source)));
    let layout = d.create_bind_group_layout(&wgc::binding_model::BindGroupLayoutDescriptor { label: None, entries: Cow::Owned(vec![entry(0, wgt::BufferBindingType::Storage { read_only: false }), entry(1, wgt::BufferBindingType::Storage { read_only: true })]) });
    let pipeline_layout = d.create_pipeline_layout(&wgc::binding_model::PipelineLayoutDescriptor { label: None, bind_group_layouts: Cow::Owned(vec![Some(layout.clone())]), immediate_size: 0 });
    let stage = wgc::pipeline::ProgrammableStageDescriptor { module, entry_point: None, constants: Default::default(), zero_initialize_workgroup_memory: true };
    let pipeline = d.create_compute_pipeline(wgc::pipeline::ComputePipelineDescriptor { label: None, layout: Some(pipeline_layout), stage, cache: None });
    let buffers: Vec<_> = (0..1000).map(|_| buffer(&d, 64, wgt::BufferUsages::STORAGE)).collect();
    let groups: Vec<_> = (0..1000).map(|i| group(&d, &layout, &[&buffers[i], &buffers[(i + 1) % 1000]])).collect();
    let mut parts = [u64::MAX; 3];
    for _ in 0..ROUNDS {
        let e = d.create_command_encoder(&wgt::CommandEncoderDescriptor { label: None });
        parts[0] = parts[0].min(time(|| {
            let mut p = e.begin_compute_pass(&wgc::command::ComputePassDescriptor { label: None, timestamp_writes: None });
            p.set_pipeline(pipeline.clone());
            for i in 0..DISPATCHES as usize {
                p.set_bind_group(0, Some(groups[i % 1000].clone()), &[]);
                p.dispatch_workgroups(1, 1, 1);
            }
            p.end();
        }));
        let mut c = None;
        parts[1] = parts[1].min(time(|| c = Some(e.finish(&wgt::CommandBufferDescriptor { label: None }))));
        parts[2] = parts[2].min(time(|| { q.submit(&[c.unwrap()]).unwrap(); }));
    }
    for (name, ns) in ["recorded", "finished", "submitted"].iter().zip(parts) {
        println!("a pass of 100,000 dispatches with a bind group each, {name}: {} us, {} ns each", ns / 1000, ns / DISPATCHES);
    }
}

fn submissions() {
    let (d, q) = open();
    let usage = wgt::BufferUsages::COPY_SRC | wgt::BufferUsages::COPY_DST;
    let (a, b) = (buffer(&d, 256, usage), buffer(&d, 256, usage));
    let data = [7u8; 64];
    best("10,000 submissions with a write and a copy each", 10_000, || time(|| for i in 0..10_000 {
        q.write_buffer(a.clone(), 0, &data);
        let e = d.create_command_encoder(&wgt::CommandEncoderDescriptor { label: None });
        e.copy_buffer_to_buffer(a.clone(), 0, b.clone(), 0, Some(256));
        q.submit(&[e.finish(&wgt::CommandBufferDescriptor { label: None })]).unwrap();
        if i % 100 == 99 { d.poll(wgt::PollType::Poll).unwrap(); }
    }));
}
