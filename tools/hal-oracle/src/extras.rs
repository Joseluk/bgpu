//! What `extras.blood` does, with wgpu-hal: mesh shaders, external textures, views, slices and arrays of textures.

use crate::setup::*;
use wgpu_hal::{AttachmentOps, CommandEncoder as _, Device as _};

const SIZE: [u32; 2] = [256, 256];
const FORMAT: wgt::TextureFormat = wgt::TextureFormat::Rgba8Unorm;
const COLOR: wgt::TextureUses = wgt::TextureUses::COLOR_TARGET;
const STORAGE: wgt::TextureUses = wgt::TextureUses::STORAGE_WRITE_ONLY;

fn empty_layout(s: &Session) -> vk::PipelineLayout {
    let desc = wgpu_hal::PipelineLayoutDescriptor {
        label: None,
        flags: wgpu_hal::PipelineLayoutFlags::empty(),
        bind_group_layouts: &[],
        immediate_size: 0,
    };
    unsafe { s.device.create_pipeline_layout(&desc).unwrap() }
}

fn begin_pass(
    s: &mut Session,
    view: &vk::TextureView,
    extent: wgt::Extent3d,
    depth_slice: Option<u32>,
    multiview_mask: Option<u32>,
    clear: f64,
) {
    unsafe {
        s.encoder
            .begin_render_pass(&wgpu_hal::RenderPassDescriptor {
                label: None,
                extent,
                sample_count: 1,
                color_attachments: &[Some(wgpu_hal::ColorAttachment {
                    target: wgpu_hal::Attachment { view, usage: COLOR },
                    depth_slice,
                    resolve_target: None,
                    ops: AttachmentOps::LOAD_CLEAR | AttachmentOps::STORE,
                    clear_value: wgt::Color {
                        r: clear,
                        g: 0.2,
                        b: 0.3,
                        a: 1.0,
                    },
                })],
                depth_stencil_attachment: None,
                multiview_mask: multiview_mask.map(|m| m.try_into().unwrap()),
                timestamp_writes: None,
                occlusion_query_set: None,
            })
            .unwrap()
    }
}

fn pipeline(
    s: &Session,
    layout: &vk::PipelineLayout,
    processor: wgpu_hal::VertexProcessor<vk::ShaderModule>,
    fragment: wgpu_hal::ProgrammableStage<vk::ShaderModule>,
    multiview_mask: Option<u32>,
) -> vk::RenderPipeline {
    let desc = wgpu_hal::RenderPipelineDescriptor {
        label: None,
        layout,
        vertex_processor: processor,
        primitive: wgt::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgt::MultisampleState::default(),
        fragment_stage: Some(fragment),
        color_targets: &[Some(FORMAT.into())],
        multiview_mask: multiview_mask.map(|m| m.try_into().unwrap()),
        cache: None,
    };
    unsafe { s.device.create_render_pipeline(&desc).unwrap() }
}

/// Three draws of mesh shaders: direct, indirect, and indirect with a count.
pub fn mesh() -> Vec<u8> {
    let mut s = std::mem::ManuallyDrop::new(Session::open());
    let (target, view) = s.target("mesh", FORMAT, SIZE, 1, COLOR | wgt::TextureUses::COPY_SRC);
    let module = s.shader(include_str!(
        "../../../pkg/bgpu-hal-examples/shaders/mesh.wgsl"
    ));
    let none = naga::back::PipelineConstants::default();
    let layout = empty_layout(&s);
    let processor = wgpu_hal::VertexProcessor::Mesh {
        task_stage: Some(stage(&module, "ts_main", &none)),
        mesh_stage: stage(&module, "ms_main", &none),
    };
    let pipeline = pipeline(
        &s,
        &layout,
        processor,
        stage(&module, "fs_main", &none),
        None,
    );
    let indirect = s.buffer(
        "indirect",
        16,
        wgt::BufferUses::MAP_WRITE | wgt::BufferUses::INDIRECT,
    );
    s.write(&indirect, &[1u32, 1, 1, 1]);
    s.begin("mesh");
    s.change(&target, wgt::TextureUses::UNINITIALIZED, COLOR);
    begin_pass(
        &mut s,
        &view,
        wgt::Extent3d {
            width: 256,
            height: 256,
            depth_or_array_layers: 1,
        },
        None,
        None,
        0.1,
    );
    let at = |x: f32, y: f32| wgpu_hal::Rect {
        x,
        y,
        w: 128.0,
        h: 128.0,
    };
    unsafe {
        let e = &mut s.encoder;
        e.set_render_pipeline(&pipeline);
        e.set_viewport(&at(0.0, 0.0), 0.0..1.0);
        e.draw_mesh_tasks(1, 1, 1);
        e.set_viewport(&at(128.0, 0.0), 0.0..1.0);
        e.draw_mesh_tasks_indirect(&indirect, 0, 1);
        e.set_viewport(&at(64.0, 128.0), 0.0..1.0);
        e.draw_mesh_tasks_indirect_count(&indirect, 0, &indirect, 12, 1);
        e.end_render_pass();
    }
    s.run();
    s.read_pixels(&target, COLOR, SIZE)
}

/// The numbers a shader gets with an external texture: two planes of BT.601, linear light, nothing turned.
pub fn external_params() -> [u32; 52] {
    let mut words = [0u32; 52];
    #[rustfmt::skip]
    let numbers: [f32; 48] = [
        1.1643, 1.1643, 1.1643, 0.0, 0.0, -0.3917, 2.0172, 0.0, 1.5960, -0.8129, 0.0, 0.0, -0.8742, 0.5317, -1.0856, 1.0,
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
        1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
        1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0,
    ];
    for (w, n) in words.iter_mut().zip(numbers) {
        *w = n.to_bits();
    }
    words[48..51].copy_from_slice(&[64, 64, 2]);
    words
}

/// A video frame through the bindings of an external texture, and three textures out of an array of four.
pub fn external() -> Vec<u8> {
    let mut s = std::mem::ManuallyDrop::new(Session::open());
    let resource = wgt::TextureUses::COPY_DST | wgt::TextureUses::RESOURCE;
    let (luma, luma_view) = s.target("luma", wgt::TextureFormat::R8Unorm, [64, 64], 1, resource);
    let data: Vec<u8> = (0..64 * 64u32)
        .map(|i| (16 + (i % 64) * 3 + (i / 64) / 4) as u8)
        .collect();
    s.write_texture(&luma, 1, [64, 64], &data);
    let (chroma, chroma_view) = s.target(
        "chroma",
        wgt::TextureFormat::Rg8Unorm,
        [32, 32],
        1,
        resource,
    );
    let data: Vec<u8> = (0..32 * 32u32)
        .flat_map(|i| [(i % 32 * 8) as u8, (i / 32 * 8) as u8])
        .collect();
    s.write_texture(&chroma, 2, [32, 32], &data);
    let params = s.buffer(
        "params",
        208,
        wgt::BufferUses::MAP_WRITE | wgt::BufferUses::UNIFORM,
    );
    s.write(&params, &external_params());
    let sampler = unsafe {
        s.device
            .create_sampler(&wgpu_hal::SamplerDescriptor {
                label: None,
                address_modes: [wgt::AddressMode::ClampToEdge; 3],
                mag_filter: wgt::FilterMode::Linear,
                min_filter: wgt::FilterMode::Linear,
                mipmap_filter: wgt::MipmapFilterMode::Nearest,
                lod_clamp: 0.0..32.0,
                compare: None,
                anisotropy_clamp: 1,
                border_color: None,
            })
            .unwrap()
    };
    let (target, view) = s.target(
        "output",
        FORMAT,
        SIZE,
        1,
        STORAGE | wgt::TextureUses::COPY_SRC,
    );
    let read = wgt::TextureUses::RESOURCE;
    let plane = |view| wgpu_hal::TextureBinding { view, usage: read };
    let bound = s.bind(&Resources {
        types: &[
            (OUTPUT, None),
            (wgt::BindingType::ExternalTexture, None),
            (
                wgt::BindingType::Sampler(wgt::SamplerBindingType::Filtering),
                None,
            ),
        ],
        samplers: &[&sampler],
        textures: &[wgpu_hal::TextureBinding {
            view: &view,
            usage: STORAGE,
        }],
        external: &[wgpu_hal::ExternalTextureBinding {
            planes: [plane(&luma_view), plane(&chroma_view), plane(&chroma_view)],
            params: wgpu_hal::BufferBinding::new_unchecked(&params, 0, 208.try_into().unwrap()),
        }],
        entries: &[(0, 1), (0, 1), (0, 1)],
        ..Resources::none(wgt::ShaderStages::COMPUTE)
    });
    s.begin("external");
    s.change(&target, wgt::TextureUses::UNINITIALIZED, STORAGE);
    let module = s.spirv(include_str!(
        "../../../pkg/bgpu-hal-examples/shaders/external.wgsl"
    ));
    s.compute(&module, &bound, SIZE);
    s.run();
    let mut pixels = s.read_pixels(&target, STORAGE, SIZE);

    let tiles: Vec<_> = [[255u8, 0, 0, 255], [0, 200, 0, 255], [0, 0, 150, 255]]
        .iter()
        .map(|texel| {
            let (texture, view) = s.target("tile", FORMAT, [1, 1], 1, resource);
            s.write_texture(&texture, 4, [1, 1], texel);
            (texture, view)
        })
        .collect();
    let sampled = wgt::BindingType::Texture {
        sample_type: wgt::TextureSampleType::Float { filterable: true },
        view_dimension: wgt::TextureViewDimension::D2,
        multisampled: false,
    };
    let bound = s.bind(&Resources {
        types: &[(OUTPUT, None), (sampled, Some(4))],
        textures: &[
            wgpu_hal::TextureBinding {
                view: &view,
                usage: STORAGE,
            },
            plane(&tiles[0].1),
            plane(&tiles[1].1),
            plane(&tiles[2].1),
        ],
        entries: &[(0, 1), (1, 3)],
        ..Resources::none(wgt::ShaderStages::COMPUTE)
    });
    s.begin("array");
    s.change(&target, wgt::TextureUses::UNINITIALIZED, STORAGE);
    let module = s.shader(include_str!(
        "../../../pkg/bgpu-hal-examples/shaders/bindless.wgsl"
    ));
    s.compute(&module, &bound, SIZE);
    s.run();
    pixels.extend(s.read_pixels(&target, STORAGE, SIZE));
    pixels
}

/// A texture with layers or slices, read whole.
fn read_layers(s: &mut Session, texture: &vk::Texture, count: u32, is_volume: bool) -> Vec<u8> {
    let bytes = 64 * 1024 * 4 * count as usize;
    let out = s.buffer(
        "layers",
        bytes as u64,
        wgt::BufferUses::MAP_READ | wgt::BufferUses::COPY_DST,
    );
    s.begin("read");
    s.change(texture, COLOR, wgt::TextureUses::COPY_SRC);
    let regions: Vec<_> = (0..if is_volume { 1 } else { count })
        .map(|layer| wgpu_hal::BufferTextureCopy {
            buffer_layout: wgt::TexelCopyBufferLayout {
                offset: u64::from(layer) * 256 * 1024,
                bytes_per_row: Some(1024),
                rows_per_image: Some(256),
            },
            texture_base: wgpu_hal::TextureCopyBase {
                array_layer: layer,
                ..base(0)
            },
            size: wgpu_hal::CopyExtent {
                width: 256,
                height: 256,
                depth: if is_volume { count } else { 1 },
            },
        })
        .collect();
    unsafe {
        s.encoder.copy_texture_to_buffer(
            texture,
            wgt::TextureUses::COPY_SRC,
            &out,
            regions.into_iter(),
        )
    };
    s.run();
    s.read(&out, bytes)
}

/// Both views of a pass with multiview, then three slices of a 3D texture, of which the middle one is drawn on.
pub fn layers() -> Vec<u8> {
    let mut s = std::mem::ManuallyDrop::new(Session::open());
    let none = naga::back::PipelineConstants::default();
    let layout = empty_layout(&s);
    let usage = COLOR | wgt::TextureUses::COPY_SRC;
    let make = |s: &Session, count, dimension, view_dimension| unsafe {
        let texture = s
            .device
            .create_texture(&wgpu_hal::TextureDescriptor {
                label: None,
                size: wgt::Extent3d {
                    width: 256,
                    height: 256,
                    depth_or_array_layers: count,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension,
                format: FORMAT,
                usage,
                memory_flags: wgpu_hal::MemoryFlags::empty(),
                texture_binding_view_dimension: Some(view_dimension),
                view_formats: vec![],
            })
            .unwrap();
        let desc = wgpu_hal::TextureViewDescriptor {
            label: None,
            format: FORMAT,
            dimension: view_dimension,
            usage: COLOR,
            range: wgt::ImageSubresourceRange::default(),
            swizzle: wgt::TextureComponentSwizzle::default(),
        };
        let view = s.device.create_texture_view(&texture, &desc).unwrap();
        (texture, view)
    };
    let extent = wgt::Extent3d {
        width: 256,
        height: 256,
        depth_or_array_layers: 1,
    };

    let mut pixels = Vec::new();
    // OpenGL draws on one layer at a time.
    if s.views >= 2 {
        let (two, two_view) = make(
            &s,
            2,
            wgt::TextureDimension::D2,
            wgt::TextureViewDimension::D2Array,
        );
        let module = s.shader(include_str!(
            "../../../pkg/bgpu-hal-examples/shaders/views.wgsl"
        ));
        let processor = wgpu_hal::VertexProcessor::Standard {
            vertex_buffers: &[],
            vertex_stage: stage(&module, "vs_main", &none),
        };
        let stereo = pipeline(
            &s,
            &layout,
            processor,
            stage(&module, "fs_main", &none),
            Some(3),
        );
        s.begin("views");
        s.change(&two, wgt::TextureUses::UNINITIALIZED, COLOR);
        begin_pass(&mut s, &two_view, extent, None, Some(3), 0.1);
        unsafe {
            s.encoder.set_render_pipeline(&stereo);
            s.encoder.draw(0, 3, 0, 1);
            s.encoder.end_render_pass();
        }
        s.run();
        pixels = read_layers(&mut s, &two, 2, false);
    }

    let (volume, volume_view) = make(
        &s,
        3,
        wgt::TextureDimension::D3,
        wgt::TextureViewDimension::D3,
    );
    let module = s.shader(include_str!(
        "../../../pkg/bgpu-hal-examples/shaders/triangle.wgsl"
    ));
    let processor = wgpu_hal::VertexProcessor::Standard {
        vertex_buffers: &[],
        vertex_stage: stage(&module, "vs_main", &none),
    };
    let flat = pipeline(
        &s,
        &layout,
        processor,
        stage(&module, "fs_main", &none),
        None,
    );
    s.begin("slices");
    s.change(&volume, wgt::TextureUses::UNINITIALIZED, COLOR);
    for slice in 0..3 {
        begin_pass(
            &mut s,
            &volume_view,
            extent,
            Some(slice),
            None,
            f64::from(slice) / 4.0,
        );
        unsafe {
            s.encoder.set_render_pipeline(&flat);
            if slice == 1 {
                s.encoder.draw(0, 3, 0, 1);
            }
            s.encoder.end_render_pass();
        }
    }
    s.run();
    pixels.extend(read_layers(&mut s, &volume, 3, true));
    pixels
}
