//! Render passes and bundles: 100,000 draws, each with another pipeline, bind group and vertex buffer.
use super::{buffer, open, time, wgc, wgt, Cow, ROUNDS};
use wgc::{command as cmd, pipeline as pipe};

const DRAWS: u64 = 100_000;
const SOURCE: &str = "@group(0) @binding(0) var<uniform> u: vec4f; @vertex fn vs(@location(0) p: vec2f) -> @builtin(position) vec4f { return p.xyxy + u; } @fragment fn fs() -> @location(0) vec4f { return u; }";

/// `on_threads` is for four threads that share the draws, and only that.
pub fn render(on_threads: bool) {
    let (d, q) = open();
    let module = d.create_shader_module(&pipe::ShaderModuleDescriptor { label: None, runtime_checks: Default::default() }, pipe::ShaderModuleSource::Wgsl(Cow::Borrowed(SOURCE)));
    let uniform = wgt::BindingType::Buffer { ty: wgt::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
    let entry = wgt::BindGroupLayoutEntry { binding: 0, visibility: wgt::ShaderStages::VERTEX_FRAGMENT, ty: uniform, count: None };
    let layout = d.create_bind_group_layout(&wgc::binding_model::BindGroupLayoutDescriptor { label: None, entries: Cow::Owned(vec![entry]) });
    let pipeline_layout = d.create_pipeline_layout(&wgc::binding_model::PipelineLayoutDescriptor { label: None, bind_group_layouts: Cow::Owned(vec![Some(layout.clone())]), immediate_size: 0 });
    let stage = || pipe::ProgrammableStageDescriptor { module: module.clone(), entry_point: None, constants: Default::default(), zero_initialize_workgroup_memory: true };
    let pipelines: Vec<_> = (0..100).map(|_| {
        let attributes = Cow::Owned(vec![wgt::VertexAttribute { format: wgt::VertexFormat::Float32x2, offset: 0, shader_location: 0 }]);
        let desc = pipe::RenderPipelineDescriptor {
            label: None, layout: Some(pipeline_layout.clone()),
            vertex: pipe::VertexState { stage: stage(), buffers: Cow::Owned(vec![Some(pipe::VertexBufferLayout { array_stride: 8, step_mode: wgt::VertexStepMode::Vertex, attributes })]) },
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
            fragment: Some(pipe::FragmentState { stage: stage(), targets: Cow::Owned(vec![Some(wgt::TextureFormat::Rgba8Unorm.into())]) }), multiview_mask: None, cache: None,
        };
        d.create_render_pipeline(desc.into())
    }).collect();
    let vertices: Vec<_> = (0..1000).map(|_| buffer(&d, 64, wgt::BufferUsages::VERTEX)).collect();
    let groups: Vec<_> = (0..1000).map(|_| super::group(&d, &layout, &[&buffer(&d, 64, wgt::BufferUsages::UNIFORM)])).collect();
    let size = wgt::Extent3d { width: 64, height: 64, depth_or_array_layers: 1 };
    let target = d.create_texture(&wgt::TextureDescriptor {
        label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgt::TextureDimension::D2, format: wgt::TextureFormat::Rgba8Unorm, usage: wgt::TextureUsages::RENDER_ATTACHMENT, view_formats: vec![],
        texture_binding_view_dimension: None,
    });
    let view = target.create_view(&Default::default());
    let begin = |e: &std::sync::Arc<cmd::CommandEncoder>| {
        let color = cmd::RenderPassColorAttachment { view: view.clone(), depth_slice: None, resolve_target: None, load_op: wgt::LoadOp::Clear(wgt::Color::BLACK), store_op: wgt::StoreOp::Store };
        e.begin_render_pass(cmd::ResolvedRenderPassDescriptor { color_attachments: Cow::Owned(vec![Some(color)]), ..Default::default() })
    };
    macro_rules! draw_all { ($p:expr) => { for i in 0..DRAWS as usize {
        $p.set_pipeline(pipelines[i % 100].clone());
        $p.set_bind_group(0, Some(groups[i % 1000].clone()), &[]);
        $p.set_vertex_buffer(0, Some(vertices[i % 1000].clone()), 0, None);
        $p.draw(3, 1, 0, 0);
    } } }
    if on_threads {
        super::best("100,000 draws on 4 threads, a pass each, recorded and finished", DRAWS, || {
            let mut all = vec![];
            let ns = time(|| std::thread::scope(|s| {
                let parts: Vec<_> = (0..4usize).map(|t| { let (d, begin, pipelines, groups, vertices) = (&d, &begin, &pipelines, &groups, &vertices); s.spawn(move || {
                    let e = d.create_command_encoder(&wgt::CommandEncoderDescriptor { label: None });
                    let mut p = begin(&e);
                    for i in t * DRAWS as usize / 4..(t + 1) * DRAWS as usize / 4 {
                        p.set_pipeline(pipelines[i % 100].clone());
                        p.set_bind_group(0, Some(groups[i % 1000].clone()), &[]);
                        p.set_vertex_buffer(0, Some(vertices[i % 1000].clone()), 0, None);
                        p.draw(3, 1, 0, 0);
                    }
                    p.end();
                    e.finish(&wgt::CommandBufferDescriptor { label: None })
                }) }).collect();
                all = parts.into_iter().map(|p| p.join().unwrap()).collect();
            }));
            q.submit(&all).unwrap();
            ns
        });
        return;
    }
    let mut parts = [u64::MAX; 7];
    let mut keep = |i: usize, ns: u64| parts[i] = parts[i].min(ns);
    for _ in 0..ROUNDS {
        let e = d.create_command_encoder(&wgt::CommandEncoderDescriptor { label: None });
        keep(0, time(|| { let mut p = begin(&e); draw_all!(p); p.end(); }));
        let mut c = None;
        keep(1, time(|| c = Some(e.finish(&wgt::CommandBufferDescriptor { label: None }))));
        keep(2, time(|| { q.submit(&[c.unwrap()]).unwrap(); }));

        let desc = cmd::RenderBundleEncoderDescriptor { color_formats: Cow::Owned(vec![Some(wgt::TextureFormat::Rgba8Unorm)]), sample_count: 1, ..Default::default() };
        let mut b = d.create_render_bundle_encoder(&desc);
        keep(3, time(|| draw_all!(b)));
        let mut bundle = None;
        keep(4, time(|| bundle = Some(b.finish(&wgt::RenderBundleDescriptor { label: None }))));
        let bundle = bundle.unwrap();
        let e = d.create_command_encoder(&wgt::CommandEncoderDescriptor { label: None });
        let mut c = None;
        keep(5, time(|| { let mut p = begin(&e); p.execute_bundles(std::slice::from_ref(&bundle)); p.end(); c = Some(e.finish(&wgt::CommandBufferDescriptor { label: None })); }));
        keep(6, time(|| { q.submit(&[c.unwrap()]).unwrap(); }));
    }
    let names = ["a pass of 100,000 draws that change everything, recorded", "the same, finished", "the same, submitted", "the same draws into a bundle, recorded", "the bundle, finished", "a pass that runs the bundle, recorded and finished", "the same, submitted"];
    for (name, ns) in names.iter().zip(parts) { println!("{name}: {} us, {} ns each", ns / 1000, ns / DRAWS); }
}
