//! What `rays.blood` does, with wgpu-hal.

use crate::setup::*;
use wgpu_hal::{
    AccelerationStructureBuildMode as Mode, AccelerationStructureUses as Uses, CommandEncoder as _,
    Device as _,
};
use wgpu_hal::{AccelerationStructureEntries as Entries, AccelerationStructureFormat as Format};

const SIZE: [u32; 2] = [256, 256];
const STORAGE: wgt::TextureUses = wgt::TextureUses::STORAGE_WRITE_ONLY;
const ACCELERATION: wgt::BindingType = wgt::BindingType::AccelerationStructure {
    vertex_return: false,
};

/// The pixels of a ray query, of a ray tracing pipeline and of a query after an update, one below the other; and what
/// was said of sizes.
pub fn rays() -> (Vec<u8>, String) {
    let mut s = std::mem::ManuallyDrop::new(Session::open());
    let input =
        wgt::BufferUses::MAP_WRITE | wgt::BufferUses::BOTTOM_LEVEL_ACCELERATION_STRUCTURE_INPUT;
    let vertices = s.buffer("vertices", 36, input);
    s.write(
        &vertices,
        &[0.0f32, 0.8, 0.0, -0.7, -0.6, 0.0, 0.9, -0.4, 0.0],
    );
    let indices = s.buffer("indices", 12, input);
    s.write(&indices, &[0u32, 1, 2]);
    let instances = s.buffer(
        "instances",
        192,
        wgt::BufferUses::MAP_WRITE | wgt::BufferUses::TOP_LEVEL_ACCELERATION_STRUCTURE_INPUT,
    );
    let read = wgt::BufferUses::MAP_READ | wgt::BufferUses::COPY_DST;
    let compact_size = s.buffer(
        "size",
        8,
        read | wgt::BufferUses::ACCELERATION_STRUCTURE_QUERY,
    );
    let scratch = s.buffer(
        "scratch",
        1 << 20,
        wgt::BufferUses::ACCELERATION_STRUCTURE_SCRATCH,
    );

    let bottom = Entries::Triangles(vec![wgpu_hal::AccelerationStructureTriangles {
        vertex_buffer: Some(&vertices),
        vertex_format: wgt::VertexFormat::Float32x3,
        first_vertex: 0,
        vertex_count: 3,
        vertex_stride: 12,
        indices: Some(wgpu_hal::AccelerationStructureTriangleIndices {
            format: wgt::IndexFormat::Uint32,
            buffer: Some(&indices),
            offset: 0,
            count: 3,
        }),
        transform: None,
        flags: wgpu_hal::AccelerationStructureGeometryFlags::OPAQUE,
    }]);
    let top = Entries::Instances(wgpu_hal::AccelerationStructureInstances {
        buffer: Some(&instances),
        offset: 0,
        count: 3,
    });
    let bottom_flags = wgpu_hal::AccelerationStructureBuildFlags::ALLOW_COMPACTION
        | wgpu_hal::AccelerationStructureBuildFlags::PREFER_FAST_TRACE;
    let top_flags = wgpu_hal::AccelerationStructureBuildFlags::ALLOW_UPDATE
        | wgpu_hal::AccelerationStructureBuildFlags::PREFER_FAST_BUILD;
    let sizes = |s: &Session, entries: &Entries<vk::Buffer>, flags| unsafe {
        s.device.get_acceleration_structure_build_sizes(
            &wgpu_hal::GetAccelerationStructureBuildSizesDescriptor { entries, flags },
        )
    };
    let boxes = Entries::AABBs(vec![wgpu_hal::AccelerationStructureAABBs {
        buffer: None,
        offset: 0,
        count: 5,
        stride: 24,
        flags: wgpu_hal::AccelerationStructureGeometryFlags::OPAQUE,
    }]);
    let (a, b, c) = (
        sizes(&s, &bottom, bottom_flags),
        sizes(&s, &top, top_flags),
        sizes(&s, &boxes, bottom_flags),
    );
    let structure = |s: &Session, size, format, allow_compaction| unsafe {
        s.device
            .create_acceleration_structure(&wgpu_hal::AccelerationStructureDescriptor {
                label: Some("structure"),
                size,
                format,
                allow_compaction,
            })
            .unwrap()
    };
    let large = structure(&s, a.acceleration_structure_size, Format::BottomLevel, true);
    let tlas = structure(&s, b.acceleration_structure_size, Format::TopLevel, false);
    let barrier = |s: &mut Session, from, to| unsafe {
        s.encoder
            .place_acceleration_structure_barrier(wgpu_hal::AccelerationStructureBarrier {
                usage: wgpu_hal::StateTransition { from, to },
            })
    };
    let build = |s: &mut Session,
                 entries: &Entries<vk::Buffer>,
                 flags,
                 mode,
                 destination: &vk::AccelerationStructure| unsafe {
        s.encoder.build_acceleration_structures(
            1,
            [wgpu_hal::BuildAccelerationStructureDescriptor {
                entries,
                mode,
                flags,
                // The same as none, but wgpu-hal gives Direct3D no address then.
                source_acceleration_structure: (mode == Mode::Update).then_some(destination),
                destination_acceleration_structure: destination,
                scratch_buffer: &scratch,
                scratch_buffer_offset: 0,
            }],
        )
    };
    s.begin("build");
    barrier(&mut s, Uses::empty(), Uses::BUILD_OUTPUT);
    build(&mut s, &bottom, bottom_flags, Mode::Build, &large);
    barrier(&mut s, Uses::BUILD_OUTPUT, Uses::QUERY_INPUT);
    unsafe {
        s.encoder
            .read_acceleration_structure_compact_size(&large, &compact_size)
    };
    s.change_buffer(
        &compact_size,
        wgt::BufferUses::ACCELERATION_STRUCTURE_QUERY,
        wgt::BufferUses::MAP_READ,
    );
    s.run();
    let compacted = u64::from_le_bytes(s.read(&compact_size, 8).try_into().unwrap());
    let blas = structure(&s, compacted, Format::BottomLevel, false);
    let address = unsafe { s.device.get_acceleration_structure_device_address(&blas) };
    let place = |s: &Session, moved: f32| {
        let mut bytes = Vec::new();
        for (x, y, scale, data, mask) in [
            (-0.6, 0.5, 0.6, 250, 0xFF),
            (0.6, 0.4 + moved, 0.9, 120, 0x01),
            (0.0, -0.7, 0.7, 60, 0xFF),
        ] {
            s.device.tlas_instance_to_bytes(
                wgpu_hal::TlasInstance {
                    transform: [scale, 0.0, 0.0, x, 0.0, scale, 0.0, y, 0.0, 0.0, 1.0, 0.0],
                    custom_data: data,
                    mask,
                    flags: wgt::AccelerationStructureInstanceFlags::empty(),
                    blas_address: address,
                    pipeline_intersection_data_offset: 0,
                },
                &mut bytes,
            );
        }
        s.write(&instances, &bytes);
    };
    place(&s, 0.0);
    s.begin("compact");
    unsafe {
        s.encoder
            .copy_acceleration_structure_to_acceleration_structure(
                &large,
                &blas,
                wgt::AccelerationStructureCopy::Compact,
            )
    };
    barrier(&mut s, Uses::COPY_DST, Uses::BUILD_INPUT);
    barrier(&mut s, Uses::empty(), Uses::BUILD_OUTPUT);
    build(&mut s, &top, top_flags, Mode::Build, &tlas);
    barrier(&mut s, Uses::BUILD_OUTPUT, Uses::SHADER_INPUT);
    s.run();

    let query = s.shader(include_str!(
        "../../../pkg/bgpu-hal-examples/shaders/ray_query.wgsl"
    ));
    let (target, view) = s.target(
        "rays",
        wgt::TextureFormat::Rgba8Unorm,
        SIZE,
        1,
        STORAGE | wgt::TextureUses::COPY_SRC,
    );
    let output = [wgpu_hal::TextureBinding {
        view: &view,
        usage: STORAGE,
    }];
    let structures = [&tlas];
    let resources = |visibility| Resources {
        types: &[(OUTPUT, None), (ACCELERATION, None)],
        textures: &output,
        structures: &structures,
        entries: &[(0, 1), (0, 1)],
        ..Resources::none(visibility)
    };
    let compute = s.bind(&resources(wgt::ShaderStages::COMPUTE));
    let mut pixels = Vec::new();
    let mut show = |s: &mut Session, from| {
        s.begin("query");
        s.change(&target, from, STORAGE);
        s.compute(&query, &compute, SIZE);
        s.run();
        pixels.extend(s.read_pixels(&target, STORAGE, SIZE));
    };
    show(&mut s, wgt::TextureUses::UNINITIALIZED);

    let traced_pixels = if IS_DX12 {
        Vec::new()
    } else {
        let traced = s.bind(&resources(wgt::ShaderStages::RAY_GENERATION));
        let module = s.shader(include_str!(
            "../../../pkg/bgpu-hal-examples/shaders/ray_pipeline.wgsl"
        ));
        let none = naga::back::PipelineConstants::default();
        unsafe {
            let pipeline = s
                .device
                .create_ray_tracing_pipeline(&wgpu_hal::RayTracingPipelineDescriptor {
                    label: None,
                    layout: &traced.layout,
                    ray_generation: stage(&module, "generate", &none),
                    miss: stage(&module, "miss", &none),
                    intersection: &[wgpu_hal::RayObjectIntersectionState {
                        closest_hit: stage(&module, "closest_hit", &none),
                        any_hit: None,
                    }],
                    max_recursion_depth: 1,
                    cache: None,
                })
                .unwrap();
            let handles = s
                .device
                .get_raytracing_pipeline_group_data(&pipeline, 0..3)
                .unwrap();
            let size = handles.len() / 3;
            let table = s.buffer(
                "table",
                768,
                wgt::BufferUses::MAP_WRITE | wgt::BufferUses::RAY_TRACING_PIPELINE_SHADER_DATA,
            );
            let mut bytes = [0u8; 768];
            for i in 0..3 {
                bytes[i * 256..][..size].copy_from_slice(&handles[i * size..][..size]);
            }
            s.write(&table, &bytes);
            let group = |i: u64| wgpu_hal::PipelineGroupData {
                buffer: &table,
                offset: i * 256,
                stride: 256,
                count: 1,
            };
            s.begin("trace");
            s.change(&target, wgt::TextureUses::UNINITIALIZED, STORAGE);
            s.encoder
                .begin_ray_tracing_pass(&wgpu_hal::RayTracingPassDescriptor {
                    label: Some("trace"),
                });
            s.encoder.set_ray_tracing_pipeline(&pipeline);
            s.encoder
                .set_bind_group(&traced.layout, 0, &traced.group, &[]);
            s.encoder
                .trace_rays([SIZE[0], SIZE[1], 1], group(0), group(1), group(2));
            s.encoder.end_ray_tracing_pass();
            s.run();
        }
        s.read_pixels(&target, STORAGE, SIZE)
    };

    place(&s, -0.9);
    s.begin("update");
    barrier(&mut s, Uses::SHADER_INPUT, Uses::BUILD_OUTPUT);
    build(&mut s, &top, top_flags, Mode::Update, &tlas);
    barrier(&mut s, Uses::BUILD_OUTPUT, Uses::SHADER_INPUT);
    s.run();
    show(&mut s, wgt::TextureUses::UNINITIALIZED);
    let half = pixels.len() / 2;
    let all = [&pixels[..half], &traced_pixels, &pixels[half..]].concat();
    let text = |x: wgpu_hal::AccelerationStructureBuildSizes| {
        format!(
            "{} {} {}",
            x.acceleration_structure_size, x.build_scratch_size, x.update_scratch_size
        )
    };
    (
        all,
        format!(
            "sizes {} / {} / {}, compacted {compacted}",
            text(a),
            text(b),
            text(c)
        ),
    )
}
