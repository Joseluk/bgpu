//! What `halmark.blood` does, with wgpu-hal.

use crate::setup::*;
use std::num::NonZeroU64;
use std::time::Instant;
use wgpu_hal::{AttachmentOps, CommandEncoder as _, Device as _, Queue as _};

const SIZE: [u32; 2] = [1024, 768];
const BUNNY_SIZE: f32 = 38.4;
const GRAVITY: f32 = -980.0;
const MAX_VELOCITY: f32 = 750.0;
const FORMAT: wgt::TextureFormat = wgt::TextureFormat::Bgra8UnormSrgb;

#[repr(C, align(256))]
#[derive(Clone, Copy)]
struct Bunny {
    position: [f32; 2],
    velocity: [f32; 2],
    color: u32,
    _pad: u32,
}

struct Context {
    encoder: vk::CommandEncoder,
    fence: vk::Fence,
    fence_value: u64,
    used: Vec<vk::CommandBuffer>,
}

struct Halmark {
    pipeline: vk::RenderPipeline,
    layout: vk::PipelineLayout,
    global_group: vk::BindGroup,
    local_group: vk::BindGroup,
    locals: vk::Buffer,
    target: vk::Texture,
    target_view: vk::TextureView,
    _rest: Vec<Box<dyn std::any::Any>>,
}

fn new(s: &mut Session, count: usize) -> Halmark {
    let module = s.shader(include_str!(
        "../../../pkg/bgpu-hal-examples/shaders/halmark.wgsl"
    ));
    let staging = s.buffer(
        "stage",
        4,
        wgt::BufferUses::MAP_WRITE | wgt::BufferUses::COPY_SRC,
    );
    s.write(&staging, &[255u8; 4]);
    let (white, white_view) = s.target(
        "white",
        wgt::TextureFormat::Rgba8UnormSrgb,
        [1, 1],
        1,
        wgt::TextureUses::COPY_DST | wgt::TextureUses::RESOURCE,
    );
    s.begin("init");
    s.change_buffer(
        &staging,
        wgt::BufferUses::empty(),
        wgt::BufferUses::COPY_SRC,
    );
    s.change(
        &white,
        wgt::TextureUses::UNINITIALIZED,
        wgt::TextureUses::COPY_DST,
    );
    let copy = wgpu_hal::BufferTextureCopy {
        buffer_layout: wgt::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: None,
        },
        texture_base: base(0),
        size: wgpu_hal::CopyExtent {
            width: 1,
            height: 1,
            depth: 1,
        },
    };
    unsafe {
        s.encoder
            .copy_buffer_to_texture(&staging, &white, std::iter::once(copy))
    };
    s.change(
        &white,
        wgt::TextureUses::COPY_DST,
        wgt::TextureUses::RESOURCE,
    );
    s.run();

    let (target, target_view) = s.target(
        "target",
        FORMAT,
        SIZE,
        1,
        wgt::TextureUses::COLOR_TARGET | wgt::TextureUses::COPY_SRC,
    );
    let uniform = wgt::BufferUses::MAP_WRITE | wgt::BufferUses::UNIFORM;
    let globals = s.buffer("global", 80, uniform);
    let (w, h) = (SIZE[0] as f32, SIZE[1] as f32);
    s.write(
        &globals,
        &[
            2.0 / w,
            0.0,
            0.0,
            0.0,
            0.0,
            2.0 / h,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
            -1.0,
            -1.0,
            0.0,
            1.0,
            BUNNY_SIZE,
            BUNNY_SIZE,
            0.0f32,
            0.0,
        ],
    );
    let locals = s.buffer("local", count as u64 * 256, uniform);
    let none = naga::back::PipelineConstants::default();
    unsafe {
        let sampler = s
            .device
            .create_sampler(&wgpu_hal::SamplerDescriptor {
                label: None,
                address_modes: [wgt::AddressMode::ClampToEdge; 3],
                mag_filter: wgt::FilterMode::Linear,
                min_filter: wgt::FilterMode::Nearest,
                mipmap_filter: wgt::MipmapFilterMode::Nearest,
                lod_clamp: 0.0..32.0,
                compare: None,
                anisotropy_clamp: 1,
                border_color: None,
            })
            .unwrap();
        let entry = |binding, visibility, ty| wgt::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let buffer = |has_dynamic_offset, size| wgt::BindingType::Buffer {
            ty: wgt::BufferBindingType::Uniform,
            has_dynamic_offset,
            min_binding_size: NonZeroU64::new(size),
        };
        let group_layout = |entries: &[wgt::BindGroupLayoutEntry]| {
            let desc = wgpu_hal::BindGroupLayoutDescriptor {
                label: None,
                flags: wgpu_hal::BindGroupLayoutFlags::empty(),
                entries,
            };
            s.device.create_bind_group_layout(&desc).unwrap()
        };
        let global_layout = group_layout(&[
            entry(0, wgt::ShaderStages::VERTEX, buffer(false, 80)),
            entry(
                1,
                wgt::ShaderStages::FRAGMENT,
                wgt::BindingType::Texture {
                    sample_type: wgt::TextureSampleType::Float { filterable: true },
                    view_dimension: wgt::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            entry(
                2,
                wgt::ShaderStages::FRAGMENT,
                wgt::BindingType::Sampler(wgt::SamplerBindingType::Filtering),
            ),
        ]);
        let local_layout = group_layout(&[entry(0, wgt::ShaderStages::VERTEX, buffer(true, 256))]);
        let bound = |binding| wgpu_hal::BindGroupEntry {
            binding,
            resource_index: 0,
            count: 1,
        };
        let global_group = s
            .device
            .create_bind_group(&wgpu_hal::BindGroupDescriptor {
                label: None,
                layout: &global_layout,
                buffers: &[wgpu_hal::BufferBinding::new_unchecked(
                    &globals,
                    0,
                    NonZeroU64::new(80).unwrap(),
                )],
                samplers: &[&sampler],
                textures: &[wgpu_hal::TextureBinding {
                    view: &white_view,
                    usage: wgt::TextureUses::RESOURCE,
                }],
                entries: &[bound(0), bound(1), bound(2)],
                acceleration_structures: &[],
                external_textures: &[],
            })
            .unwrap();
        let local_group = s
            .device
            .create_bind_group(&wgpu_hal::BindGroupDescriptor {
                label: None,
                layout: &local_layout,
                buffers: &[wgpu_hal::BufferBinding::new_unchecked(
                    &locals,
                    0,
                    NonZeroU64::new(256).unwrap(),
                )],
                samplers: &[],
                textures: &[],
                entries: &[bound(0)],
                acceleration_structures: &[],
                external_textures: &[],
            })
            .unwrap();
        let layout = s
            .device
            .create_pipeline_layout(&wgpu_hal::PipelineLayoutDescriptor {
                label: None,
                flags: wgpu_hal::PipelineLayoutFlags::empty(),
                bind_group_layouts: &[Some(&global_layout), Some(&local_layout)],
                immediate_size: 0,
            })
            .unwrap();
        let pipeline = s
            .device
            .create_render_pipeline(&wgpu_hal::RenderPipelineDescriptor {
                label: None,
                layout: &layout,
                vertex_processor: wgpu_hal::VertexProcessor::Standard {
                    vertex_buffers: &[],
                    vertex_stage: stage(&module, "vs_main", &none),
                },
                primitive: wgt::PrimitiveState {
                    topology: wgt::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgt::MultisampleState::default(),
                fragment_stage: Some(stage(&module, "fs_main", &none)),
                color_targets: &[Some(wgt::ColorTargetState {
                    format: FORMAT,
                    blend: Some(wgt::BlendState::ALPHA_BLENDING),
                    write_mask: wgt::ColorWrites::ALL,
                })],
                multiview_mask: None,
                cache: None,
            })
            .unwrap();
        let rest: Vec<Box<dyn std::any::Any>> = vec![Box::new((
            sampler,
            global_layout,
            local_layout,
            globals,
            white,
            white_view,
            module,
            staging,
        ))];
        Halmark {
            pipeline,
            layout,
            global_group,
            local_group,
            locals,
            target,
            target_view,
            _rest: rest,
        }
    }
}

fn begin_pass(e: &mut vk::CommandEncoder, h: &Halmark) {
    unsafe {
        e.begin_render_pass(&wgpu_hal::RenderPassDescriptor {
            label: None,
            extent: wgt::Extent3d {
                width: SIZE[0],
                height: SIZE[1],
                depth_or_array_layers: 1,
            },
            sample_count: 1,
            color_attachments: &[Some(wgpu_hal::ColorAttachment {
                target: wgpu_hal::Attachment {
                    view: &h.target_view,
                    usage: wgt::TextureUses::COLOR_TARGET,
                },
                depth_slice: None,
                resolve_target: None,
                ops: AttachmentOps::LOAD_CLEAR | AttachmentOps::STORE,
                clear_value: wgt::Color {
                    r: 0.1,
                    g: 0.2,
                    b: 0.3,
                    a: 1.0,
                },
            })],
            depth_stencil_attachment: None,
            multiview_mask: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        })
        .unwrap();
        e.set_render_pipeline(&h.pipeline);
        e.set_bind_group(&h.layout, 0, &h.global_group, &[]);
    }
}

fn draw_bunnies(e: &mut vk::CommandEncoder, h: &Halmark, count: u32) {
    for i in 0..count {
        unsafe {
            e.set_bind_group(&h.layout, 1, &h.local_group, &[i * 256]);
            e.draw(0, 4, 0, 1);
        }
    }
}

/// The pixels of the last frame, and how many microseconds each took.
pub fn halmark(count: usize, frames: u64) -> (Vec<u8>, u128) {
    let mut s = std::mem::ManuallyDrop::new(Session::open());
    let h = std::mem::ManuallyDrop::new(new(&mut s, count));
    let mut bunnies: Vec<Bunny> = (0..count as u64)
        .map(|i| Bunny {
            position: [0.0, 100.0 + (i * 13 % 601) as f32],
            velocity: [
                (i * 37 % 256) as f32 / 255.0 * MAX_VELOCITY - MAX_VELOCITY * 0.5,
                0.0,
            ],
            color: 0xFF00_0000 | (i * 2_654_435 % 0x100_0000) as u32,
            _pad: 0,
        })
        .collect();
    let context = |s: &Session| unsafe {
        let desc = wgpu_hal::CommandEncoderDescriptor {
            label: Some("frame"),
            queue: &s.queue,
        };
        std::mem::ManuallyDrop::new(Context {
            encoder: s.device.create_command_encoder(&desc).unwrap(),
            fence: s.device.create_fence().unwrap(),
            fence_value: 0,
            used: vec![],
        })
    };
    let mut contexts = [context(&s), context(&s)];
    let start = Instant::now();
    for frame in 0..frames {
        let delta = 0.01;
        for b in &mut bunnies {
            b.position[0] += b.velocity[0] * delta;
            b.position[1] += b.velocity[1] * delta;
            b.velocity[1] += GRAVITY * delta;
            if (b.velocity[0] > 0.0 && b.position[0] + 0.5 * BUNNY_SIZE > SIZE[0] as f32)
                || (b.velocity[0] < 0.0 && b.position[0] - 0.5 * BUNNY_SIZE < 0.0)
            {
                b.velocity[0] *= -1.0;
            }
            if b.velocity[1] < 0.0 && b.position[1] < 0.5 * BUNNY_SIZE {
                b.velocity[1] *= -1.0;
            }
        }
        s.write(&h.locals, &bunnies);
        let c = &mut contexts[frame as usize % 2];
        c.fence_value = frame + 1;
        unsafe {
            c.encoder.begin_encoding(Some("frame")).unwrap();
            let barrier = wgpu_hal::TextureBarrier {
                texture: &h.target,
                range: wgt::ImageSubresourceRange::default(),
                usage: wgpu_hal::StateTransition {
                    from: wgt::TextureUses::UNINITIALIZED,
                    to: wgt::TextureUses::COLOR_TARGET,
                },
                queue_family_ownership_transfer: None,
            };
            c.encoder.transition_textures(std::iter::once(barrier));
            begin_pass(&mut c.encoder, &h);
            draw_bunnies(&mut c.encoder, &h, count as u32);
            c.encoder.end_render_pass();
            let commands = c.encoder.end_encoding().unwrap();
            s.queue
                .submit(&[&commands], &[], (&c.fence, c.fence_value))
                .unwrap();
            c.used.push(commands);
            let other = &mut *contexts[(frame as usize + 1) % 2];
            s.device
                .wait(&other.fence, other.fence_value, None)
                .unwrap();
            other.encoder.reset_all(other.used.drain(..));
        }
    }
    let spent = start.elapsed().as_micros() / u128::from(frames);
    unsafe { s.queue.wait_for_idle().unwrap() };
    (
        s.read_pixels(&h.target, wgt::TextureUses::COLOR_TARGET, SIZE),
        spent,
    )
}

/// Microseconds to record `count` draws: the best of `rounds` times.
pub fn record(count: u32, rounds: u32, rebinds: bool) -> u128 {
    let mut s = std::mem::ManuallyDrop::new(Session::open());
    let h = std::mem::ManuallyDrop::new(new(&mut s, count as usize));
    let mut best = u128::MAX;
    for _ in 0..rounds {
        s.begin("record");
        begin_pass(&mut s.encoder, &h);
        unsafe { s.encoder.set_bind_group(&h.layout, 1, &h.local_group, &[0]) };
        let start = Instant::now();
        if rebinds {
            draw_bunnies(&mut s.encoder, &h, count);
        } else {
            for _ in 0..count {
                unsafe { s.encoder.draw(0, 4, 0, 1) };
            }
        }
        best = best.min(start.elapsed().as_nanos());
        unsafe {
            s.encoder.end_render_pass();
            let commands = s.encoder.end_encoding().unwrap();
            s.encoder.reset_all(std::iter::once(commands));
        }
    }
    best / 1000
}

/// How long the queue takes to submit the draws that `record` records, in microseconds.
pub fn submit(s: Session, count: u32, rounds: u32, rebinds: bool) -> u128 {
    let mut s = std::mem::ManuallyDrop::new(s);
    let h = std::mem::ManuallyDrop::new(new(&mut s, count as usize));
    s.begin("submit");
    begin_pass(&mut s.encoder, &h);
    unsafe { s.encoder.set_bind_group(&h.layout, 1, &h.local_group, &[0]) };
    if rebinds {
        draw_bunnies(&mut s.encoder, &h, count);
    } else {
        for _ in 0..count {
            unsafe { s.encoder.draw(0, 4, 0, 1) };
        }
    }
    unsafe { s.encoder.end_render_pass() };
    let commands = unsafe { s.encoder.end_encoding().unwrap() };
    let mut best = u128::MAX;
    for _ in 0..rounds {
        s.last += 1;
        let start = Instant::now();
        unsafe {
            s.queue
                .submit(&[&commands], &[], (&s.fence, s.last))
                .unwrap()
        };
        best = best.min(start.elapsed().as_nanos());
        assert!(unsafe { s.device.wait(&s.fence, s.last, None) }.unwrap());
    }
    best / 1000
}
