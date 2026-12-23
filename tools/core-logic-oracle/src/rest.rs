//! `rest SEED STEPS`: random arguments for what is neither tracking nor pipelines. `bgpu-core-parity rest` must print
//! the same.

use crate::random::Random;
use crate::wgpu_core::{
    bind::{compat, Binder},
    binding_model::{
        BindGroup, BindGroupLayout, EntryMap, ExclusivePipeline, LateSizedBufferGroup,
        PipelineLayout,
    },
    commands::{
        self, CurrentEntry, DrawError, MetadataEntry, TextureSurfaceDiscard, VertexLimits,
        VertexStep,
    },
    conv,
    init_tracker::{
        BufferInitTracker, MemoryInitKind, TextureInitRange, TextureInitTracker,
        TextureInitTrackerAction,
    },
    resource::Texture,
};
use naga::ShaderStage;
use std::{collections::HashMap, error::Error, fmt::Write, sync::Arc};
use wgpu_core::validation as val;
use wgt::{BindGroupLayoutEntry, BindingType, Limits};

fn chain(e: &dyn Error) -> String {
    let mut out = e.to_string();
    if let Some(s) = e.source() {
        write!(out, " | {}", chain(s)).unwrap();
    }
    out.replace('\n', "\\n")
}

fn bits64(r: &mut Random) -> u64 {
    (u64::from(r.below(1 << 31)) << 33)
        ^ (u64::from(r.below(1 << 31)) << 16)
        ^ u64::from(r.below(1 << 31))
}

fn usages(out: &mut String, r: &mut Random, steps: u32) {
    for i in 0..128 + steps {
        let words = if i < 128 {
            let one = 1u128 << i;
            [one as u64, (one >> 64) as u64]
        } else {
            [bits64(r), bits64(r)]
        };
        let features = wgt::Features::from_bits_truncate(wgt::FeatureBits(words));
        let downlevel = wgt::DownlevelFlags::from_bits_truncate(words[1] as u32);
        let caps = wgpu_core::device::features_to_naga_capabilities(features, downlevel);
        let layout = conv::bind_group_layout_flags(features).bits();
        let buffer = wgt::BufferUsages::from_bits_retain(wgt::BufferUsagesBits([
            words[0] as u32,
            (words[0] >> 32) as u32,
        ]));
        let buffer = conv::map_buffer_usage(buffer).bits();
        let usage = wgt::TextureUsages::from_bits_retain(words[0] as u32);
        let aspects = hal::FormatAspects::from_bits_truncate((words[1] >> 40) as u8);
        let flags = wgt::TextureFormatFeatureFlags::from_bits_truncate((words[1] >> 20) as u32);
        let texture = conv::map_texture_usage(usage, aspects, flags).bits();
        let back =
            conv::map_texture_usage_from_hal(wgt::TextureUses::from_bits_truncate(words[0] as u32))
                .bits();
        writeln!(out, "{} {layout} {buffer} {texture} {back}", caps.bits()).unwrap();
    }
    let dimensions = [
        wgt::TextureDimension::D1,
        wgt::TextureDimension::D2,
        wgt::TextureDimension::D3,
    ];
    for name in crate::pipelines::formats() {
        let format: wgt::TextureFormat = crate::pipelines::parse_name(name);
        for dimension in dimensions {
            let usage = wgt::TextureUsages::from_bits_truncate(r.below(1 << 17));
            let features = wgt::TextureFormatFeatures {
                allowed_usages: wgt::TextureUsages::from_bits_truncate(r.below(1 << 17)),
                flags: wgt::TextureFormatFeatureFlags::from_bits_truncate(r.below(1 << 11)),
            };
            let desc = wgt::TextureDescriptor {
                label: (),
                size: Default::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension,
                format,
                usage,
                view_formats: vec![],
                texture_binding_view_dimension: None,
            };
            let uses = conv::map_texture_usage_for_texture(&desc, &features).bits();
            writeln!(out, "{uses}").unwrap();
        }
        let storage = val::map_storage_format_to_naga(format);
        let copy = conv::is_valid_external_image_copy_dst_texture_format(format);
        writeln!(out, "{format:?} {storage:?} {copy}").unwrap();
    }
}

fn color_limits(out: &mut String, r: &mut Random, steps: u32) {
    let all: Vec<wgt::TextureFormat> = crate::pipelines::formats()
        .iter()
        .map(|n| crate::pipelines::parse_name(n))
        .filter(|f: &wgt::TextureFormat| f.target_pixel_byte_cost().is_some())
        .collect();
    for _ in 0..steps {
        let list: Vec<_> = (0..r.below(9))
            .map(|_| all[r.below(all.len() as u32) as usize])
            .collect();
        let limit = r.below(80);
        let e = val::validate_color_attachment_bytes_per_sample(list.iter().copied(), limit);
        writeln!(out, "{}", e.map_or_else(|e| chain(&e), |()| "ok".into())).unwrap();
        let e = val::check_color_attachment_count(list.len(), r.below(9));
        writeln!(out, "{}", e.map_or_else(|e| chain(&e), |()| "ok".into())).unwrap();
    }
}

/// Limits of adapters that cover some buckets and not others.
fn buckets(out: &mut String, r: &mut Random, steps: u32) {
    use hal::Instance as _;
    let mut options = wgt::BackendOptions::default();
    options.noop.enable = true;
    let desc = hal::InstanceDescriptor {
        name: "oracle",
        flags: wgt::InstanceFlags::empty(),
        memory_budget_thresholds: Default::default(),
        backend_options: options,
        telemetry: None,
        display: None,
    };
    for step in 0..steps {
        // SAFETY: the back end does nothing.
        let mut a = unsafe {
            let instance = hal::noop::Context::init(&desc).unwrap();
            hal::DynExposedAdapter::from(instance.enumerate_adapters(None, None).remove(0))
        };
        a.info.device_type = if r.one_in(4) {
            wgt::DeviceType::Cpu
        } else {
            wgt::DeviceType::DiscreteGpu
        };
        a.info.subgroup_min_size = 4 << r.below(5);
        a.info.subgroup_max_size = a.info.subgroup_min_size << r.below(4);
        if step > 0 {
            for _ in 0..r.below(3) {
                let limits = &mut a.capabilities.limits;
                let values = [
                    0,
                    1,
                    4,
                    8,
                    9,
                    16,
                    29,
                    30,
                    48,
                    64,
                    256,
                    1024,
                    16384,
                    32768,
                    49152,
                    65536,
                    1 << 29,
                    1 << 30,
                ];
                let value = values[r.below(18) as usize];
                match r.below(10) {
                    0 => limits.max_bind_groups = value,
                    1 => limits.max_buffer_size = u64::from(value),
                    2 => limits.max_color_attachment_bytes_per_sample = value,
                    3 => limits.max_compute_workgroup_storage_size = value,
                    4 => limits.max_sampled_textures_per_shader_stage = value,
                    5 => limits.max_storage_buffer_binding_size = u64::from(value),
                    6 => limits.max_storage_buffers_per_shader_stage = value,
                    7 => limits.max_vertex_attributes = value,
                    8 => limits.max_texture_dimension_1d = value,
                    _ => limits.max_dynamic_uniform_buffers_per_pipeline_layout = value,
                }
            }
            if r.one_in(2) {
                let words = if r.one_in(2) {
                    [1u64 << r.below(64), 0]
                } else {
                    [0, 1u64 << r.below(24)]
                };
                a.features
                    .remove(wgt::Features::from_bits_truncate(wgt::FeatureBits(words)));
            }
        }
        let Some(a) = wgpu_core::limits::apply_limit_buckets(a) else {
            writeln!(out, "none").unwrap();
            continue;
        };
        let was = a.info.limit_bucket.as_ref().unwrap();
        let words = a.features.bits().0;
        let raw = was.raw_features.bits().0;
        writeln!(
            out,
            "{} {}..{} {words:?} was {}..{} {raw:?}",
            was.name,
            a.info.subgroup_min_size,
            a.info.subgroup_max_size,
            was.raw_subgroup_min_size,
            was.raw_subgroup_max_size,
        )
        .unwrap();
        for l in [&a.capabilities.limits, &was.raw_limits] {
            Limits::unlimited().check_limits_with_fail_fn(l, false, |name, _, value| {
                write!(out, "{name}={value} ").unwrap();
            });
            writeln!(out).unwrap();
        }
    }
}

fn draws(out: &mut String, r: &mut Random, steps: u32) {
    for _ in 0..steps {
        let n = r.below(5);
        let mut sizes = Vec::new();
        let mut layout = Vec::new();
        for _ in 0..n {
            sizes.push((r.below(8) > 0).then(|| u64::from(r.below(400))));
            let step = VertexStep {
                stride: u64::from(r.below(4) * 8),
                last_stride: u64::from(r.below(40)),
                mode: if r.one_in(2) {
                    wgt::VertexStepMode::Vertex
                } else {
                    wgt::VertexStepMode::Instance
                },
            };
            layout.push((r.below(8) > 0).then_some(step));
        }
        let limits = VertexLimits::new(sizes.into_iter(), &layout);
        let (first, count) = (r.below(20), r.below(30));
        let text = |e: Result<(), DrawError>| e.map_or_else(|e| chain(&e), |()| "ok".into());
        writeln!(out, "{} {}", limits.vertex_limit, limits.instance_limit).unwrap();
        writeln!(out, "{}", text(limits.validate_vertex_limit(first, count))).unwrap();
        writeln!(
            out,
            "{}",
            text(limits.validate_instance_limit(first, count))
        )
        .unwrap();
    }
    let e = DrawError::IndexBeyondLimit {
        last_index: 9,
        index_limit: 5,
    };
    writeln!(out, "{}", chain(&e)).unwrap();
    let e = DrawError::MeshPipelineMultiviewLimitsViolated {
        highest_view_index: 4,
        max_multiviews: 2,
    };
    writeln!(out, "{}", chain(&e)).unwrap();
}

fn indirect(out: &mut String, r: &mut Random, steps: u32) {
    let mut place: Option<CurrentEntry> = None;
    for _ in 0..steps {
        let more = 64 + u64::from(r.below(2000));
        let align = 1 << r.below(9);
        let limits = Limits {
            max_storage_buffer_binding_size: 2 * u64::from(align) + more,
            min_storage_buffer_offset_alignment: align,
            ..Limits::default()
        };
        let size = 20 + 4 * u64::from(r.below(1500));
        let dispatch_limits = Limits {
            min_storage_buffer_offset_alignment: 32 << r.below(4),
            ..Limits::default()
        };
        let offset = 4 * u64::from(r.below(((size - 12) / 4 + 1) as u32));
        let (aligned, rest) = commands::dispatch_params(&dispatch_limits, offset, size);
        writeln!(
            out,
            "{} {aligned} {rest}",
            commands::dispatch_binding_size(size, &dispatch_limits)
        )
        .unwrap();
        let indexed = r.one_in(2);
        let args = if indexed { 20 } else { 16 };
        let offset = 4 * u64::from(r.below(((size - args) / 4 + 1) as u32));
        let (dynamic, rest) = commands::calculate_src_offsets(size, &limits, offset, args);
        let at = commands::get_subrange_impl(&mut place, args + if r.one_in(9) { 4096 } else { 0 });
        let limit = |r: &mut Random| bits64(r) >> (r.below(63) + 1);
        let (a, b) = (limit(r), limit(r));
        let m = MetadataEntry::new(indexed, rest, at.offset, a, b);
        writeln!(
            out,
            "{} {dynamic} {rest} {} {} {} {} {} {}",
            commands::calculate_src_buffer_binding_size(size, &limits),
            at.index,
            at.offset,
            m.src_offset,
            m.dst_offset,
            m.vertex_or_index_limit,
            m.instance_limit,
        )
        .unwrap();
    }
}

fn timestamps(out: &mut String, r: &mut Random, steps: u32) {
    for i in 0..steps + 81 * 9 {
        // Every power of two and what is next to it, then anything up to 2^40.
        let bits = if i < 81 * 9 {
            ((i / 9 + 87) << 23) + i % 9 - 4
        } else {
            (87 << 23) + r.below(80 << 23)
        };
        let (multiplier, shift) = commands::compute_timestamp_period(f32::from_bits(bits));
        writeln!(out, "{bits} {multiplier} {shift}").unwrap();
    }
}

fn entry(r: &mut Random, binding: u32) -> BindGroupLayoutEntry {
    use wgt::*;
    let size = std::num::NonZeroU64::new(u64::from(r.below(3)) * 16);
    let ty = match r.below(6) {
        0 => BindingType::Buffer {
            ty: BufferBindingType::Storage {
                read_only: r.one_in(2),
            },
            has_dynamic_offset: r.one_in(2),
            min_binding_size: size,
        },
        1 => BindingType::Buffer {
            ty: BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: size,
        },
        2 => BindingType::Sampler(SamplerBindingType::NonFiltering),
        3 => BindingType::Texture {
            sample_type: TextureSampleType::Float {
                filterable: r.one_in(2),
            },
            view_dimension: TextureViewDimension::CubeArray,
            multisampled: false,
        },
        4 => BindingType::StorageTexture {
            access: StorageTextureAccess::ReadWrite,
            format: TextureFormat::Astc {
                block: AstcBlock::B10x5,
                channel: AstcChannel::Hdr,
            },
            view_dimension: TextureViewDimension::D3,
        },
        _ => BindingType::AccelerationStructure {
            vertex_return: r.one_in(2),
        },
    };
    let bits = [r.below(8), r.below(64)];
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::from_bits_truncate(ShaderStagesBits(bits)),
        ty,
        count: std::num::NonZeroU32::new(r.below(3)),
    }
}

fn binding(out: &mut String, r: &mut Random, steps: u32) {
    let layouts: Vec<_> = (0..12)
        .map(|index| {
            let mut entries = EntryMap::default();
            for _ in 0..r.below(4) {
                let binding = r.below(5);
                entries.0.insert(binding, entry(r, binding));
            }
            // Layouts with the same entries are the same.
            entries.0.insert(100 + index, entry(r, 100 + index));
            let exclusive_pipeline = match r.below(8) {
                0 => ExclusivePipeline::Render(r.below(2)),
                1 => ExclusivePipeline::Compute(r.below(2)),
                2 => ExclusivePipeline::RayTracing(r.below(2)),
                _ => ExclusivePipeline::None,
            };
            let late = entries
                .0
                .values()
                .filter(|e| {
                    matches!(
                        e.ty,
                        BindingType::Buffer {
                            min_binding_size: None,
                            ..
                        }
                    )
                })
                .map(|e| e.binding)
                .collect();
            Arc::new(BindGroupLayout {
                label: format!("l{index}"),
                index,
                entries,
                late_sized_bindings: late,
                exclusive_pipeline,
            })
        })
        .collect();
    let pipelines: Vec<_> = (0..6)
        .map(|_| {
            let list = (0..r.below(9))
                .map(|_| (!r.one_in(4)).then(|| layouts[r.below(12) as usize].clone()));
            Arc::new(PipelineLayout {
                bind_group_layouts: list.collect(),
                immediate_size: r.below(2) * 4,
            })
        })
        .collect();
    let mut binder = Binder::new();
    let mut layout = 0;
    for step in 0..steps {
        match r.below(12) {
            0..=2 => {
                layout = r.below(6) as usize;
                let changed = binder.change_pipeline_layout(&pipelines[layout]);
                writeln!(out, "{step}: layout {layout} {changed}").unwrap();
            }
            3..=8 => {
                let index = r.below(8) as usize;
                let mut own = layouts[r.below(12) as usize].clone();
                if let Some(Some(l)) = pipelines[layout].bind_group_layouts.get(index) {
                    if r.below(8) > 0 {
                        own = l.clone();
                    }
                }
                let sizes = own
                    .late_sized_bindings
                    .iter()
                    .map(|_| wgt::BufferSize::new(8 + u64::from(r.below(40))).unwrap());
                let group = BindGroup {
                    label: format!("g{step}"),
                    index: step,
                    late_buffer_binding_sizes: sizes.collect(),
                    layout: own,
                };
                let offsets: Vec<_> = (0..r.below(3)).map(|_| r.below(1000)).collect();
                binder.assign_group(index, &Arc::new(group), &offsets);
                writeln!(out, "{step}: group {index}").unwrap();
            }
            9 => {
                let index = r.below(8) as usize;
                binder.clear_group(index);
                writeln!(out, "{step}: clear {index}").unwrap();
            }
            10 if r.one_in(10) => {
                binder.reset();
                writeln!(out, "{step}: reset").unwrap();
            }
            _ => writeln!(out, "{step}: start {}", binder.take_rebind_start_index()).unwrap(),
        }
        let start = r.below(4) as usize;
        for (index, group, offsets) in binder.list_valid_with_start(start) {
            write!(out, "{index}={}{offsets:?} ", group.index).unwrap();
        }
        let active: Vec<_> = binder.list_active().map(|g| g.index).collect();
        writeln!(out, "{active:?} {:?}", binder.last_assigned_index()).unwrap();
        let late: Vec<_> = (0..8)
            .map(|i| {
                let l = binder
                    .pipeline_layout
                    .as_ref()
                    .and_then(|p| p.bind_group_layouts.get(i)?.as_ref());
                let sizes = l.map_or(0, |l| l.late_sized_bindings.len());
                LateSizedBufferGroup {
                    shader_sizes: (0..sizes).map(|_| u64::from(r.below(16))).collect(),
                }
            })
            .collect();
        writeln!(
            out,
            "{}",
            binder
                .check_compatibility("P", &late)
                .map_or_else(|e| chain(&*e), |()| "ok".into())
        )
        .unwrap();
        let (a, b) = (
            &layouts[r.below(12) as usize],
            &layouts[r.below(12) as usize],
        );
        if let Err(e) = compat::check(a, b) {
            let list: Vec<_> = e.errors().map(|e| e.to_string()).collect();
            writeln!(out, "{}", list.join(" | ")).unwrap();
        }
    }
}

fn memory(out: &mut String, r: &mut Random, steps: u32) {
    for step in 0..steps {
        let textures: Vec<_> = (0..3)
            .map(|index| {
                Arc::new(Texture {
                    index,
                    label: String::new(),
                    dimension: if index == 2 {
                        wgt::TextureDimension::D3
                    } else {
                        wgt::TextureDimension::D2
                    },
                    full_range: wgt::TextureSelector {
                        mips: 0..3,
                        layers: 0..if index == 2 { 1 } else { 5 },
                    },
                })
            })
            .collect();
        let mut status: Vec<_> = textures
            .iter()
            .map(|t| TextureInitTracker::new(3, t.full_range.layers.end))
            .collect();
        for _ in 0..r.below(6) {
            let (t, mip) = (r.below(3) as usize, r.below(3) as usize);
            let from = r.below(textures[t].full_range.layers.end);
            status[t].mips[mip].drain(from..textures[t].full_range.layers.end);
        }
        let mut actions = commands::CommandBufferTextureMemoryActions::default();
        writeln!(out, "{step}:").unwrap();
        for _ in 0..r.below(10) {
            let t = r.below(3) as usize;
            let mip = r.below(3);
            if r.one_in(2) {
                actions.discards.push(TextureSurfaceDiscard {
                    texture: textures[t].clone(),
                    mip_level: mip,
                    layer_or_depth_slice: r.below(5),
                });
                continue;
            }
            let layers = textures[t].full_range.layers.end;
            let from = r.below(layers);
            let action = TextureInitTrackerAction {
                texture: textures[t].clone(),
                range: TextureInitRange {
                    mip_range: mip..mip + 1 + r.below(3 - mip),
                    layer_range: from..from + 1 + r.below(layers - from),
                },
                kind: if r.one_in(2) {
                    MemoryInitKind::ImplicitlyInitialized
                } else {
                    MemoryInitKind::NeedsInitializedMemory
                },
            };
            let slice = r.below(4);
            let slices = (t == 2 && r.one_in(2)).then_some(slice..slice + 1);
            for c in actions.register_init_action(&status[t], &action, slices) {
                writeln!(
                    out,
                    "now {} {} {}",
                    c.texture.index, c.mip_level, c.layer_or_depth_slice
                )
                .unwrap();
            }
        }
        for a in &actions.init_actions {
            writeln!(
                out,
                "{} {:?} {:?} {:?}",
                a.texture.index, a.range.mip_range, a.range.layer_range, a.kind
            )
            .unwrap();
        }
        for d in &actions.discards {
            writeln!(
                out,
                "discard {} {} {}",
                d.texture.index, d.mip_level, d.layer_or_depth_slice
            )
            .unwrap();
        }
        let mut buffers: HashMap<_, _> = (0..3)
            .map(|i| (i, BufferInitTracker::new(64 * u64::from(i + 1))))
            .collect();
        let mut list = Vec::new();
        for _ in 0..r.below(12) {
            let b = r.below(3);
            let from = 4 * r.below(16 * (b + 1));
            let to = from + 1 + r.below(64 * (b + 1) - from);
            let kind = if r.one_in(2) {
                MemoryInitKind::ImplicitlyInitialized
            } else {
                MemoryInitKind::NeedsInitializedMemory
            };
            list.push((b, u64::from(from)..u64::from(to), kind));
        }
        for (b, range) in commands::buffer_clears(list, &mut buffers) {
            writeln!(out, "clear {b} {range:?}").unwrap();
        }
    }
}

/// Texts that no shader gets out of `check_stage`, or that the device never asks for.
fn texts(out: &mut String) {
    use val::StageError as S;
    let bind = naga::ResourceBinding {
        group: 1,
        binding: 2,
    };
    let list = [
        S::NoEntryPointWithName("a \"b\"".into()),
        S::NoEntryPointWithNameForStage {
            name: "x".into(),
            stage: ShaderStage::RayGeneration,
        },
        S::NoEntryPoints,
        S::NoEntryPointForStage(ShaderStage::Mesh),
        S::AmbiguousEntryPoint,
        S::AmbiguousEntryPointForStage(ShaderStage::ClosestHit),
        S::InvalidWorkgroupSize(val::InvalidWorkgroupSizeError::Zero {
            dimensions: [1, 0, 2],
        }),
        S::DrawIdError,
        S::PerVertexNotTriangles,
        S::Binding(
            bind,
            val::BindingError::BadStorageFormat(wgt::TextureFormat::Rgba8UnormSrgb),
        ),
        S::Binding(
            bind,
            val::BindingError::WrongBufferAddressSpace {
                space: naga::AddressSpace::TaskPayload,
            },
        ),
    ];
    for e in list {
        writeln!(out, "{}", chain(&e)).unwrap();
    }
    for name in crate::pipelines::VERTEX_FORMATS {
        let format: wgt::VertexFormat = crate::pipelines::parse_name(name);
        writeln!(
            out,
            "{format:?} {}",
            val::InterfaceVar::vertex_attribute(format)
        )
        .unwrap();
    }
}

pub fn run(seed: u64, steps: u32) -> String {
    let mut r = Random::new(seed);
    let mut out = String::new();
    usages(&mut out, &mut r, steps);
    color_limits(&mut out, &mut r, steps);
    buckets(&mut out, &mut r, steps);
    draws(&mut out, &mut r, steps);
    indirect(&mut out, &mut r, steps);
    timestamps(&mut out, &mut r, steps);
    binding(&mut out, &mut r, steps);
    memory(&mut out, &mut r, steps);
    texts(&mut out);
    out
}
