//! What `triangle.blood` and `scene.blood` draw, with wgpu-hal.

use crate::setup::*;
use std::num::NonZeroU64;
use wgpu_hal::{AttachmentOps, CommandEncoder as _, Device as _};

const SIZE: [u32; 2] = [256, 256];
const EXTENT: wgt::Extent3d = wgt::Extent3d {
    width: 256,
    height: 256,
    depth_or_array_layers: 1,
};
const FORMAT: wgt::TextureFormat = wgt::TextureFormat::Rgba8Unorm;

pub fn triangle() -> Vec<u8> {
    // The process ends right after, so nothing is taken down.
    let mut s = std::mem::ManuallyDrop::new(Session::open());
    let (target, view) = s.target(
        "target",
        FORMAT,
        SIZE,
        1,
        wgt::TextureUses::COLOR_TARGET | wgt::TextureUses::COPY_SRC,
    );
    let module = s.shader(include_str!(
        "../../../pkg/bgpu-hal-examples/shaders/triangle.wgsl"
    ));
    let none = naga::back::PipelineConstants::default();
    unsafe {
        let layout = s
            .device
            .create_pipeline_layout(&wgpu_hal::PipelineLayoutDescriptor {
                label: None,
                flags: wgpu_hal::PipelineLayoutFlags::empty(),
                bind_group_layouts: &[],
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
                primitive: wgt::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgt::MultisampleState::default(),
                fragment_stage: Some(stage(&module, "fs_main", &none)),
                color_targets: &[Some(FORMAT.into())],
                multiview_mask: None,
                cache: None,
            })
            .unwrap();
        s.begin("triangle");
        s.change(
            &target,
            wgt::TextureUses::UNINITIALIZED,
            wgt::TextureUses::COLOR_TARGET,
        );
        s.encoder
            .begin_render_pass(&wgpu_hal::RenderPassDescriptor {
                label: Some("triangle"),
                extent: EXTENT,
                sample_count: 1,
                color_attachments: &[Some(wgpu_hal::ColorAttachment {
                    target: wgpu_hal::Attachment {
                        view: &view,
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
        s.encoder.set_render_pipeline(&pipeline);
        s.encoder.draw(0, 3, 0, 1);
        s.encoder.end_render_pass();
        s.run();
    }
    s.read_pixels(&target, wgt::TextureUses::COLOR_TARGET, SIZE)
}

/// Corners and texture coordinates of a square.
pub const VERTICES: [f32; 16] = [
    -0.5, -0.5, 0.0, 1.0, 0.5, -0.5, 1.0, 1.0, 0.5, 0.5, 1.0, 0.0, -0.5, 0.5, 0.0, 0.0,
];
pub const SHIFTS: [f32; 6] = [0.0, 0.0, 0.3, 0.2, -0.4, 0.5];

/// The pixels, and how many samples passed the tests in each of two queries.
pub fn scene() -> (Vec<u8>, [u64; 2]) {
    // The process ends right after, so nothing is taken down.
    let mut s = std::mem::ManuallyDrop::new(Session::open());
    let color = wgt::TextureUses::COLOR_TARGET;
    let depth_format = wgt::TextureFormat::Depth24PlusStencil8;
    let depth_usage = wgt::TextureUses::DEPTH_WRITE | wgt::TextureUses::STENCIL_WRITE;
    let (many, many_view) = s.target("many samples", FORMAT, SIZE, 4, color);
    let (target, view) = s.target(
        "target",
        FORMAT,
        SIZE,
        1,
        color | wgt::TextureUses::COPY_SRC,
    );
    let (depth, depth_view) = s.target("depth", depth_format, SIZE, 4, depth_usage);
    let module = s.shader(include_str!(
        "../../../pkg/bgpu-hal-examples/shaders/scene.wgsl"
    ));

    let map = wgt::BufferUses::MAP_WRITE;
    let vertices = s.buffer("vertices", 64, map | wgt::BufferUses::VERTEX);
    s.write(&vertices, &VERTICES);
    let shifts = s.buffer("shifts", 24, map | wgt::BufferUses::VERTEX);
    s.write(&shifts, &SHIFTS);
    let indices = s.buffer("indices", 12, map | wgt::BufferUses::INDEX);
    s.write(&indices, &[0u16, 1, 2, 2, 3, 0]);
    let indirect = s.buffer("indirect", 40, map | wgt::BufferUses::INDIRECT);
    s.write(&indirect, &[3u32, 1, 0, 0, 0, 6, 1, 0, 0, 2]);
    let tints = s.buffer("tints", 512, map | wgt::BufferUses::UNIFORM);
    let mut data = [0f32; 128];
    data[..4].copy_from_slice(&[1.0, 0.8, 0.6, 1.0]);
    data[64..68].copy_from_slice(&[0.3, 0.9, 1.0, 0.5]);
    s.write(&tints, &data);
    let results = s.buffer(
        "results",
        16,
        wgt::BufferUses::MAP_READ | wgt::BufferUses::COPY_DST,
    );

    let texels = s.buffer("texels", 1024, map | wgt::BufferUses::COPY_SRC);
    let mut bytes = [0u8; 1024];
    for y in 0..4usize {
        for x in 0..4usize {
            let on = (x + y) % 2 == 0;
            bytes[y * 256 / 2 + x * 4..][..4].copy_from_slice(&if on {
                [255, 255, 255, 255]
            } else {
                [40, 60 + 40 * y as u8, 90, 255]
            });
        }
    }
    for i in 0..4usize {
        bytes[512 + (i / 2) * 128 + (i % 2) * 4..][..4].copy_from_slice(&[
            200,
            30 * i as u8,
            0,
            255,
        ]);
    }
    s.write(&texels, &bytes);
    let none = naga::back::PipelineConstants::default();
    let mut bias = naga::back::PipelineConstants::default();
    bias.insert("BIAS".into(), 0.05);
    unsafe {
        let texture = s
            .device
            .create_texture(&wgpu_hal::TextureDescriptor {
                label: Some("texture"),
                size: wgt::Extent3d {
                    width: 4,
                    height: 4,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 2,
                sample_count: 1,
                dimension: wgt::TextureDimension::D2,
                format: wgt::TextureFormat::Rgba8UnormSrgb,
                usage: wgt::TextureUses::COPY_DST | wgt::TextureUses::RESOURCE,
                memory_flags: wgpu_hal::MemoryFlags::empty(),
                texture_binding_view_dimension: Some(wgt::TextureViewDimension::D2),
                view_formats: vec![],
            })
            .unwrap();
        let texture_view = s.view(
            &texture,
            wgt::TextureFormat::Rgba8UnormSrgb,
            wgt::TextureUses::RESOURCE,
        );
        let sampler = s
            .device
            .create_sampler(&wgpu_hal::SamplerDescriptor {
                label: None,
                address_modes: [
                    wgt::AddressMode::Repeat,
                    wgt::AddressMode::MirrorRepeat,
                    wgt::AddressMode::ClampToEdge,
                ],
                mag_filter: wgt::FilterMode::Linear,
                min_filter: wgt::FilterMode::Linear,
                mipmap_filter: wgt::MipmapFilterMode::Linear,
                lod_clamp: 0.0..32.0,
                compare: None,
                anisotropy_clamp: 4,
                border_color: None,
            })
            .unwrap();
        let entry = |binding, visibility, ty| wgt::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let group_layout = s
            .device
            .create_bind_group_layout(&wgpu_hal::BindGroupLayoutDescriptor {
                label: None,
                flags: wgpu_hal::BindGroupLayoutFlags::empty(),
                entries: &[
                    entry(
                        0,
                        wgt::ShaderStages::FRAGMENT,
                        wgt::BindingType::Buffer {
                            ty: wgt::BufferBindingType::Uniform,
                            has_dynamic_offset: true,
                            min_binding_size: None,
                        },
                    ),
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
                ],
            })
            .unwrap();
        let bound = |binding| wgpu_hal::BindGroupEntry {
            binding,
            resource_index: 0,
            count: 1,
        };
        let group = s
            .device
            .create_bind_group(&wgpu_hal::BindGroupDescriptor {
                label: None,
                layout: &group_layout,
                buffers: &[wgpu_hal::BufferBinding::new_unchecked(
                    &tints,
                    0,
                    NonZeroU64::new(16).unwrap(),
                )],
                samplers: &[&sampler],
                textures: &[wgpu_hal::TextureBinding {
                    view: &texture_view,
                    usage: wgt::TextureUses::RESOURCE,
                }],
                entries: &[bound(0), bound(1), bound(2)],
                acceleration_structures: &[],
                external_textures: &[],
            })
            .unwrap();
        let layout = s
            .device
            .create_pipeline_layout(&wgpu_hal::PipelineLayoutDescriptor {
                label: None,
                flags: wgpu_hal::PipelineLayoutFlags::empty(),
                bind_group_layouts: &[Some(&group_layout)],
                immediate_size: 16,
            })
            .unwrap();
        let attribute = |format, offset, shader_location| wgt::VertexAttribute {
            format,
            offset,
            shader_location,
        };
        let two = wgt::VertexFormat::Float32x2;
        let marks = wgt::StencilFaceState {
            compare: wgt::CompareFunction::Always,
            fail_op: wgt::StencilOperation::Keep,
            depth_fail_op: wgt::StencilOperation::Keep,
            pass_op: wgt::StencilOperation::IncrementClamp,
        };
        let reads = wgt::StencilFaceState {
            compare: wgt::CompareFunction::Less,
            fail_op: wgt::StencilOperation::Keep,
            depth_fail_op: wgt::StencilOperation::Keep,
            pass_op: wgt::StencilOperation::Keep,
        };
        let pipeline = |face, write, blend, constants| {
            s.device
                .create_render_pipeline(&wgpu_hal::RenderPipelineDescriptor {
                    label: None,
                    layout: &layout,
                    vertex_processor: wgpu_hal::VertexProcessor::Standard {
                        vertex_buffers: &[
                            Some(wgpu_hal::VertexBufferLayout {
                                array_stride: 16,
                                step_mode: wgt::VertexStepMode::Vertex,
                                attributes: &[attribute(two, 0, 0), attribute(two, 8, 1)],
                            }),
                            Some(wgpu_hal::VertexBufferLayout {
                                array_stride: 8,
                                step_mode: wgt::VertexStepMode::Instance,
                                attributes: &[attribute(two, 0, 2)],
                            }),
                        ],
                        vertex_stage: stage(&module, "vs_main", &none),
                    },
                    primitive: wgt::PrimitiveState {
                        cull_mode: Some(wgt::Face::Back),
                        ..Default::default()
                    },
                    depth_stencil: Some(wgt::DepthStencilState {
                        format: depth_format,
                        depth_write_enabled: Some(write),
                        depth_compare: Some(wgt::CompareFunction::LessEqual),
                        stencil: wgt::StencilState {
                            front: face,
                            back: face,
                            read_mask: 0xFF,
                            write_mask: 0xFF,
                        },
                        bias: wgt::DepthBiasState {
                            constant: 2,
                            slope_scale: 1.0,
                            clamp: 0.0,
                        },
                    }),
                    multisample: wgt::MultisampleState {
                        count: 4,
                        mask: !0,
                        alpha_to_coverage_enabled: false,
                    },
                    fragment_stage: Some(stage(&module, "fs_main", constants)),
                    color_targets: &[Some(wgt::ColorTargetState {
                        format: FORMAT,
                        blend,
                        write_mask: wgt::ColorWrites::ALL,
                    })],
                    multiview_mask: None,
                    cache: None,
                })
                .unwrap()
        };
        let solid = pipeline(marks, true, None, &none);
        let constant = wgt::BlendComponent {
            src_factor: wgt::BlendFactor::Constant,
            dst_factor: wgt::BlendFactor::OneMinusConstant,
            operation: wgt::BlendOperation::Add,
        };
        let glass = pipeline(
            reads,
            false,
            Some(wgt::BlendState {
                color: constant,
                alpha: wgt::BlendComponent::OVER,
            }),
            &bias,
        );
        let queries = s
            .device
            .create_query_set(&wgt::QuerySetDescriptor {
                label: None,
                ty: wgt::QueryType::Occlusion,
                count: 2,
            })
            .unwrap();

        s.begin("scene");
        s.change(
            &texture,
            wgt::TextureUses::UNINITIALIZED,
            wgt::TextureUses::COPY_DST,
        );
        let copy = |offset, mip, size| wgpu_hal::BufferTextureCopy {
            buffer_layout: wgt::TexelCopyBufferLayout {
                offset,
                bytes_per_row: Some(128),
                rows_per_image: None,
            },
            texture_base: base(mip),
            size: wgpu_hal::CopyExtent {
                width: size,
                height: size,
                depth: 1,
            },
        };
        s.encoder.copy_buffer_to_texture(
            &texels,
            &texture,
            [copy(0, 0, 4), copy(512, 1, 2)].into_iter(),
        );
        s.change(
            &texture,
            wgt::TextureUses::COPY_DST,
            wgt::TextureUses::RESOURCE,
        );
        s.change(&many, wgt::TextureUses::UNINITIALIZED, color);
        s.change(&target, wgt::TextureUses::UNINITIALIZED, color);
        s.change(&depth, wgt::TextureUses::UNINITIALIZED, depth_usage);
        s.encoder.reset_queries(&queries, 0..2);
        s.encoder
            .begin_render_pass(&wgpu_hal::RenderPassDescriptor {
                label: Some("scene"),
                extent: EXTENT,
                sample_count: 4,
                color_attachments: &[Some(wgpu_hal::ColorAttachment {
                    target: wgpu_hal::Attachment {
                        view: &many_view,
                        usage: color,
                    },
                    depth_slice: None,
                    resolve_target: Some(wgpu_hal::Attachment {
                        view: &view,
                        usage: color,
                    }),
                    ops: AttachmentOps::LOAD_CLEAR | AttachmentOps::STORE_DISCARD,
                    clear_value: wgt::Color {
                        r: 0.05,
                        g: 0.1,
                        b: 0.15,
                        a: 1.0,
                    },
                })],
                depth_stencil_attachment: Some(wgpu_hal::DepthStencilAttachment {
                    target: wgpu_hal::Attachment {
                        view: &depth_view,
                        usage: depth_usage,
                    },
                    depth_ops: AttachmentOps::LOAD_CLEAR | AttachmentOps::STORE_DISCARD,
                    stencil_ops: AttachmentOps::LOAD_CLEAR | AttachmentOps::STORE_DISCARD,
                    depth_read_only: false,
                    stencil_read_only: false,
                    clear_value: (1.0, 0),
                }),
                multiview_mask: None,
                timestamp_writes: None,
                occlusion_query_set: Some(&queries),
            })
            .unwrap();
        let e = &mut s.encoder;
        let immediates = |x: f32, y: f32, scale: f32, depth: f32| {
            [x.to_bits(), y.to_bits(), scale.to_bits(), depth.to_bits()]
        };
        e.set_vertex_buffer(
            0,
            wgpu_hal::BufferBinding::new_unchecked(&vertices, 0, 64u64),
        );
        e.set_vertex_buffer(1, wgpu_hal::BufferBinding::new_unchecked(&shifts, 0, 24u64));
        e.set_index_buffer(
            wgpu_hal::BufferBinding::new_unchecked(&indices, 0, 12u64),
            wgt::IndexFormat::Uint16,
        );
        e.set_render_pipeline(&solid);
        e.set_stencil_reference(0);
        e.set_bind_group(&layout, 0, &group, &[0]);
        e.set_immediates(&layout, 0, &immediates(0.1, -0.2, 0.9, 0.2));
        e.begin_query(&queries, 0);
        e.draw_indexed(0, 6, 0, 0, 3);
        e.end_query(&queries, 0);
        e.set_immediates(&layout, 0, &immediates(-0.5, 0.4, 0.5, 0.1));
        e.draw_indirect(&indirect, 0, 1);
        e.set_scissor_rect(&wgpu_hal::Rect {
            x: 20,
            y: 30,
            w: 200,
            h: 180,
        });
        e.set_render_pipeline(&glass);
        e.set_stencil_reference(1);
        e.set_blend_constants(&[0.5, 0.25, 0.75, 1.0]);
        e.set_bind_group(&layout, 0, &group, &[256]);
        e.set_immediates(&layout, 0, &immediates(0.0, 0.0, 1.6, 0.0));
        e.begin_query(&queries, 1);
        e.draw_indexed(0, 6, 0, 0, 1);
        e.end_query(&queries, 1);
        e.set_viewport(
            &wgpu_hal::Rect {
                x: 128.0,
                y: 0.0,
                w: 128.0,
                h: 96.0,
            },
            0.0..0.5,
        );
        e.set_stencil_reference(0);
        e.draw_indexed_indirect(&indirect, 20, 1);
        e.end_render_pass();
        e.copy_query_results(&queries, 0..2, &results, 0, NonZeroU64::new(8).unwrap());
        s.change_buffer(
            &results,
            wgt::BufferUses::COPY_DST,
            wgt::BufferUses::MAP_READ,
        );
        s.run();
    }
    let bytes = s.read(&results, 16);
    let count = |i: usize| u64::from_le_bytes(bytes[i * 8..][..8].try_into().unwrap());
    (s.read_pixels(&target, color, SIZE), [count(0), count(1)])
}
