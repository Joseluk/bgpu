//! Times passes of 100,000 dispatches and of 100,000 draws over the back end that does nothing, at the same work as
//! `bgpu-bench`. Each figure is that of the fastest of some rounds.

use std::time::Instant;

const ROUNDS: u32 = 15;
const COUNT: usize = 100_000;

/// The least of each of the three parts: recording, finishing and submitting.
struct Parts([u128; 3]);

impl Parts {
    fn see(&mut self, at: [Instant; 4]) {
        for i in 0..3 {
            self.0[i] = self.0[i].min((at[i + 1] - at[i]).as_nanos());
        }
    }

    fn tell(&self, what: &str) {
        for (name, ns) in ["recorded", "finished", "submitted"].iter().zip(self.0) {
            println!(
                "{what}, {name}: {} us, {} ns each",
                ns / 1000,
                ns / COUNT as u128
            );
        }
    }
}

fn main() {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::NOOP;
    desc.flags = wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL;
    desc.backend_options.noop.enable = true;
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    dispatches(&device, &queue);
    draws(&device, &queue);
}

fn buffer(device: &wgpu::Device, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 64,
        usage,
        mapped_at_creation: false,
    })
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    all: &[&wgpu::Buffer],
) -> wgpu::BindGroup {
    let entries: Vec<_> = all
        .iter()
        .enumerate()
        .map(|(i, b)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: b.as_entire_binding(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}

fn module(device: &wgpu::Device, source: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

fn dispatches(device: &wgpu::Device, queue: &wgpu::Queue) {
    let source = "@group(0) @binding(0) var<storage, read_write> a: array<u32>; @group(0) @binding(1) var<storage, read> b: array<u32>; @compute @workgroup_size(1) fn main() { a[0] = b[0]; }";
    let module = module(device, source);
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: None,
        compilation_options: Default::default(),
        cache: None,
    });
    let layout = pipeline.get_bind_group_layout(0);
    let buffers: Vec<_> = (0..1000)
        .map(|_| buffer(device, wgpu::BufferUsages::STORAGE))
        .collect();
    let groups: Vec<_> = (0..1000)
        .map(|i| group(device, &layout, &[&buffers[i], &buffers[(i + 1) % 1000]]))
        .collect();
    let mut parts = Parts([u128::MAX; 3]);
    for _ in 0..ROUNDS {
        let mut encoder = device.create_command_encoder(&Default::default());
        let start = Instant::now();
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        for i in 0..COUNT {
            pass.set_bind_group(0, &groups[i % 1000], &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        drop(pass);
        let recorded = Instant::now();
        let commands = encoder.finish();
        let finished = Instant::now();
        queue.submit([commands]);
        parts.see([start, recorded, finished, Instant::now()]);
    }
    parts.tell("through the API, a pass of 100,000 dispatches with a bind group each");
}

const DRAWN: &str = "@group(0) @binding(0) var<uniform> u: vec4f; @vertex fn vs(@location(0) p: vec2f) -> @builtin(position) vec4f { return p.xyxy + u; } @fragment fn fs() -> @location(0) vec4f { return u; }";

fn draws(device: &wgpu::Device, queue: &wgpu::Queue) {
    let module = module(device, DRAWN);
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let pipelines: Vec<_> = (0..100)
        .map(|_| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: None,
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 8,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x2],
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: None,
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        })
        .collect();
    let vertices: Vec<_> = (0..1000)
        .map(|_| buffer(device, wgpu::BufferUsages::VERTEX))
        .collect();
    let groups: Vec<_> = (0..1000)
        .map(|_| {
            group(
                device,
                &layout,
                &[&buffer(device, wgpu::BufferUsages::UNIFORM)],
            )
        })
        .collect();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let target = texture.create_view(&Default::default());
    let mut parts = Parts([u128::MAX; 3]);
    for _ in 0..ROUNDS {
        let mut encoder = device.create_command_encoder(&Default::default());
        let start = Instant::now();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        for i in 0..COUNT {
            pass.set_pipeline(&pipelines[i % 100]);
            pass.set_bind_group(0, &groups[i % 1000], &[]);
            pass.set_vertex_buffer(0, vertices[i % 1000].slice(..));
            pass.draw(0..3, 0..1);
        }
        drop(pass);
        let recorded = Instant::now();
        let commands = encoder.finish();
        let finished = Instant::now();
        queue.submit([commands]);
        parts.see([start, recorded, finished, Instant::now()]);
    }
    parts.tell("through the API, a pass of 100,000 draws that change everything");
}
