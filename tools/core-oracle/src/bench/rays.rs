//! Acceleration structures and ray tracing passes: 10,000 bottom level structures, a top level one with 100,000 instances of
//! them, and 100,000 traces in one with 100, each with another bind group.
use super::{buffer, open_with, time, wgc, wgt, Arc, Cow, ROUNDS};
use wgc::{pipeline as pipe, ray_tracing as rt};

const BLASES: usize = 10_000;
const INSTANCES: usize = 100_000;
const TRACES: usize = 100_000;
const SOURCE: &str = "enable wgpu_ray_tracing_pipeline; enable wgpu_ray_query; var<ray_payload> p: u32; var<incoming_ray_payload> q: u32; @group(0) @binding(0) var s: acceleration_structure; @ray_generation fn gen() { traceRay(s, RayDesc(0u, 0xFFu, 0.1, 100.0, vec3f(0.0), vec3f(0.0, 0.0, 1.0)), &p); } @miss @incoming_payload(q) fn miss() {} @closest_hit @incoming_payload(q) fn hit() { q = 1u; }";

pub fn rays() {
    let (d, q) = open_with(&wgt::DeviceDescriptor {
        required_features: wgt::Features::EXPERIMENTAL_RAY_QUERY | wgt::Features::EXPERIMENTAL_RAY_TRACING_PIPELINES,
        required_limits: wgt::Limits {
            max_blas_primitive_count: 1000, max_blas_geometry_count: 4, max_tlas_instance_count: 100_000, max_acceleration_structures_per_shader_stage: 1, max_ray_dispatch_count: 1000, max_ray_recursion_depth: 1,
            ..Default::default()
        },
        experimental_features: unsafe { wgt::ExperimentalFeatures::enabled() },
        ..Default::default()
    });
    let size = wgt::BlasTriangleGeometrySizeDescriptor { vertex_format: wgt::VertexFormat::Float32x3, vertex_count: 3, index_format: None, index_count: None, flags: wgt::AccelerationStructureGeometryFlags::empty() };
    let vertices = buffer(&d, 64, wgt::BufferUsages::BLAS_INPUT | wgt::BufferUsages::COPY_DST);
    let tlas = |max_instances| {
        let (t, e) = d.create_tlas(&wgt::CreateTlasDescriptor { label: None, max_instances, flags: wgt::AccelerationStructureFlags::empty(), update_mode: wgt::AccelerationStructureUpdateMode::Build });
        assert!(e.is_none());
        t
    };
    let (large, small) = (tlas(INSTANCES as u32), tlas(100));
    let module = d.create_shader_module(&pipe::ShaderModuleDescriptor { label: None, runtime_checks: Default::default() }, pipe::ShaderModuleSource::Wgsl(Cow::Borrowed(SOURCE)));
    let stage = || pipe::ProgrammableStageDescriptor { module: module.clone(), entry_point: None, constants: Default::default(), zero_initialize_workgroup_memory: true };
    let (pipeline, e) = d.create_ray_tracing_pipeline(wgc::ray_tracing_pipeline::RayTracingPipelineDescriptor {
        label: None, layout: None, ray_generation: stage(), miss: stage(), intersections: vec![wgc::ray_tracing_pipeline::RayTracingIntersectionDescriptor::Triangle { closest_hit: stage(), any_hit: None }],
        max_recursion_depth: 1, cache: None,
    });
    assert!(e.is_none());
    let layout = pipeline.get_bind_group_layout(0).0;
    let groups: Vec<_> = (0..1000).map(|_| {
        let entry = wgc::binding_model::BindGroupEntry { binding: 0, resource: wgc::binding_model::BindingResource::AccelerationStructure(small.clone()) };
        d.create_bind_group(&wgc::binding_model::BindGroupDescriptor { label: None, layout: layout.clone(), entries: Cow::Owned(vec![entry]) })
    }).collect();
    let mut parts = [u64::MAX; 8];
    let mut keep = |i: usize, ns: u64| parts[i] = parts[i].min(ns);
    for _ in 0..ROUNDS {
        let mut blases: Vec<Arc<wgc::resource::Blas>> = Vec::with_capacity(BLASES);
        let desc = wgt::CreateBlasDescriptor { label: None, flags: wgt::AccelerationStructureFlags::empty(), update_mode: wgt::AccelerationStructureUpdateMode::Build };
        keep(0, time(|| for _ in 0..BLASES { blases.push(d.create_blas(&desc, wgt::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] }).0); }));
        let instances = |n: usize| -> Vec<_> {
            (0..n).map(|i| Some(rt::OwnedTlasInstance {
                blas: blases[i % BLASES].clone(), transform: [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.], custom_data: 0, mask: 0xFF, intersection_index: 0, flags: wgt::AccelerationStructureInstanceFlags::empty(),
            })).collect()
        };
        for (k, (bottom, top)) in [(&blases[..], None), (&[][..], Some((&large, INSTANCES))), (&[][..], Some((&small, 100)))].into_iter().enumerate() {
            let entries = bottom.iter().map(|b| rt::BlasBuildEntry {
                blas: b.clone(),
                geometries: rt::BlasGeometries::TriangleGeometries(Box::new(std::iter::once(rt::BlasTriangleGeometry {
                    size: &size, vertex_buffer: vertices.clone(), index_buffer: None, transform_buffer: None, first_vertex: 0, vertex_stride: 12, first_index: None, transform_buffer_offset: None,
                }))),
            });
            let tops: Vec<_> = top.into_iter().map(|(t, n)| rt::ArcTlasPackage { tlas: t.clone(), instances: instances(n), lowest_unmodified: 0 }).collect();
            let e = d.create_command_encoder(&wgt::CommandEncoderDescriptor { label: None });
            let mut c = None;
            let recorded = time(|| { e.build_acceleration_structures(entries, tops); c = Some(e.finish(&wgt::CommandBufferDescriptor { label: None })); });
            let submitted = time(|| { q.submit(&[c.unwrap()]).unwrap(); });
            if k < 2 { keep(1 + 2 * k, recorded); keep(2 + 2 * k, submitted); }
        }
        let e = d.create_command_encoder(&wgt::CommandEncoderDescriptor { label: None });
        keep(5, time(|| {
            let mut p = e.begin_ray_tracing_pass(&wgc::command::RayTracingPassDescriptor { label: None });
            p.set_pipeline(pipeline.clone());
            for i in 0..TRACES { p.set_bind_group(0, Some(groups[i % 1000].clone()), &[]); p.trace_rays(1, 1, 1); }
            p.end();
        }));
        let mut c = None;
        keep(6, time(|| c = Some(e.finish(&wgt::CommandBufferDescriptor { label: None }))));
        keep(7, time(|| { q.submit(&[c.unwrap()]).unwrap(); }));
    }
    let names = ["10,000 bottom level structures, made", "their build, recorded and finished", "the same, submitted", "a build of 100,000 instances of them, recorded and finished", "the same, submitted", "a pass of 100,000 traces with a bind group each, recorded", "the same, finished", "the same, submitted"];
    let counts = [BLASES, BLASES, BLASES, INSTANCES, INSTANCES, TRACES, TRACES, TRACES];
    for ((name, ns), n) in names.iter().zip(parts).zip(counts) { println!("{name}: {} us, {} ns each", ns / 1000, ns / n as u64); }
}
