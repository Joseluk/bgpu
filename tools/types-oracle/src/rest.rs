//! Surfaces, texts, allocator reports and source locations.

use crate::formats::name;
use crate::{line, Out};
use wgpu_types::*;

fn surfaces(out: &mut Out) {
    use SurfaceColorSpace as S;
    for s in [
        S::Auto,
        S::Srgb,
        S::ExtendedSrgbLinear,
        S::DisplayP3,
        S::Bt2100Pq,
        S::Bt2100Hlg,
        S::ExtendedSrgb,
        S::ExtendedDisplayP3,
        S::PassThrough,
    ] {
        line!(
            out,
            "P space {s:?} {:?} {}",
            s.to_color_spaces().map(|c| c.bits()),
            s.is_hdr()
        );
    }
    let defaults = SurfaceCapabilities::default();
    line!(
        out,
        "P capabilities {} {:?} {}",
        defaults.formats.len(),
        defaults.alpha_modes,
        defaults.usages.bits()
    );
    let capabilities = SurfaceCapabilities {
        format_capabilities: vec![
            SurfaceFormatCapabilities {
                format: TextureFormat::Bgra8Unorm,
                color_spaces: SurfaceColorSpaces::SRGB,
            },
            SurfaceFormatCapabilities {
                format: TextureFormat::Rgba16Float,
                color_spaces: SurfaceColorSpaces::BT2100_PQ,
            },
            SurfaceFormatCapabilities {
                format: TextureFormat::Bgra8Unorm,
                color_spaces: SurfaceColorSpaces::DISPLAY_P3,
            },
        ],
        ..Default::default()
    };
    for f in [
        TextureFormat::Bgra8Unorm,
        TextureFormat::Rgba16Float,
        TextureFormat::R8Unorm,
    ] {
        line!(
            out,
            "P spaces {} {}",
            name(f),
            capabilities.color_spaces(f).bits()
        );
    }
    let values = [
        None,
        Some(0.0),
        Some(80.0),
        Some(1000.0),
        Some(f32::INFINITY),
        Some(f32::NAN),
    ];
    for current in values {
        for max_nits in values {
            for sdr_white_nits in values {
                for high_dynamic_range in [None, Some(false), Some(true)] {
                    let info = DisplayHdrInfo {
                        headroom: Some(DisplayHeadroom {
                            current,
                            ..Default::default()
                        }),
                        luminance: Some(DisplayLuminance {
                            max_nits,
                            sdr_white_nits,
                            ..Default::default()
                        }),
                        coarse: Some(DisplayCoarseRange {
                            high_dynamic_range,
                            gamut: None,
                        }),
                        ..Default::default()
                    };
                    let headroom = info.tone_map_headroom().map(f32::to_bits);
                    line!(out, "P headroom {headroom:?}");
                }
            }
        }
    }
    line!(
        out,
        "P present {:?} {:?} {:?}",
        PresentMode::default(),
        CompositeAlphaMode::default(),
        SurfaceColorSpace::default()
    );
}

fn texts(out: &mut Out) {
    for backend in Backend::ALL {
        line!(
            out,
            "M backend {backend} {}",
            Backends::from(backend).bits()
        );
    }
    line!(out, "M count {}", Backend::COUNT);
    let lists = [
        "",
        " ",
        "vulkan",
        "VK,DX12",
        "d3d12, metal ,mtl",
        "opengl,gles,gl",
        "webgpu,noop",
        "bogus",
        "vulkan,,gl",
        "\u{a0}vk\u{2003},\tGL\n",
    ];
    for (i, list) in lists.iter().enumerate() {
        line!(
            out,
            "M backends {i}={}",
            Backends::from_comma_list(list).bits()
        );
    }
    for e in [
        PollError::Timeout,
        PollError::WrongSubmissionIndex(7, 3),
        PollError::CantWait,
    ] {
        line!(out, "M {e}");
    }
    for q in [
        QueryType::Occlusion,
        QueryType::Timestamp,
        QueryType::PipelineStatistics(PipelineStatisticsTypes::all()),
    ] {
        line!(out, "M {q}");
    }
    for status in [
        PollStatus::QueueEmpty,
        PollStatus::WaitSucceeded,
        PollStatus::Poll,
    ] {
        line!(
            out,
            "M {} {}",
            status.is_queue_empty(),
            status.wait_finished()
        );
    }
    line!(out, "M {}", RequestAdapterError::EnvNotSet);
    let mut seed = 1u64;
    let mut next = || {
        seed = seed * 48271 % 0x7fff_ffff;
        Backends::from_bits_truncate((seed >> 8) as u32)
    };
    for _ in 0..200 {
        let e = RequestAdapterError::NotFound {
            active_backends: next(),
            requested_backends: next() | next(),
            supported_backends: next() | next(),
            no_fallback_backends: next(),
            no_adapter_backends: next() & next(),
            incompatible_surface_backends: next() & next(),
        };
        line!(out, "M {e}");
    }
    let adapter = AdapterInfo::new(DeviceType::Cpu, Backend::Noop);
    line!(
        out,
        "M adapter [{}{}{}{}] {} {} {} {} {}",
        adapter.name,
        adapter.driver,
        adapter.driver_info,
        adapter.device_pci_bus_id,
        adapter.vendor,
        adapter.device,
        adapter.subgroup_min_size,
        adapter.subgroup_max_size,
        adapter.queue_families.len()
    );
    let checks = [
        ShaderRuntimeChecks::checked(),
        ShaderRuntimeChecks::unchecked(),
        Default::default(),
    ];
    for c in checks {
        line!(
            out,
            "M checks {} {} {} {} {} {}",
            c.bounds_checks,
            c.force_loop_bounding,
            c.ray_query_initialization_tracking,
            c.task_shader_dispatch_tracking,
            c.mesh_shader_primitive_indices_clamp,
            c.int_div_checks
        );
    }
    for major in 0..8 {
        for minor in 0..11 {
            line!(
                out,
                "M dxc {:?} {:?}",
                DxcShaderModel::from_parts(major, minor),
                DxcShaderModel::from_dxc_version(major, minor)
            );
        }
    }
    for text in [
        "",
        "dxc",
        "DynamicDXC",
        "staticdxc",
        "FXC",
        "auto",
        "C:/A/Dxc.dll",
    ] {
        line!(
            out,
            "M compiler {:?}",
            text.parse::<Dx12Compiler>().unwrap()
        );
    }
    line!(out, "M compiler {:?}", Dx12Compiler::default_dynamic_dxc());
    line!(
        out,
        "M instance {} {} {}",
        InstanceFlags::debugging().bits(),
        InstanceFlags::advanced_debugging().bits(),
        InstanceFlags::from_build_config().bits()
    );
}

fn reports(out: &mut Out) {
    let mut sizes = vec![0u64, 1, 1023, 1024, 1029, 1152, u64::MAX, u64::MAX - 1024];
    for shift in 1..63 {
        let base = 1u64 << shift;
        sizes.extend([
            base - 1,
            base,
            base + base / 200,
            base + base / 8,
            base * 3 / 2 + 5,
        ]);
    }
    for unit in [1u64 << 10, 1 << 20, 1 << 30, 1 << 40] {
        for hundredths in 0..200 {
            sizes.push(unit + unit * hundredths / 200);
        }
    }
    for &size in &sizes {
        let a = AllocationReport {
            name: String::new(),
            offset: 0,
            size,
        };
        line!(out, "N {a:?}");
    }
    let names = [
        "",
        "plain",
        "q\"uote",
        "back\\slash",
        "a\nb\tc\rd\0e",
        "\u{1}\u{7f}\u{85}",
        "é𝄞'",
    ];
    let allocations: Vec<AllocationReport> = names
        .iter()
        .enumerate()
        .map(|(i, n)| AllocationReport {
            name: n.to_string(),
            offset: i as u64,
            size: (i as u64 % 3) * 4096,
        })
        .collect();
    let report = AllocatorReport {
        allocations,
        blocks: vec![MemoryBlockReport {
            size: 1,
            allocations: 0..7,
        }],
        total_allocated_bytes: 123_456_789,
        total_reserved_bytes: 1 << 33,
    };
    line!(out, "N {report:?}");
    for limit in [0, 1, 4, 100] {
        line!(out, "N {report:.limit$?}");
    }
}

fn compilation(out: &mut Out) {
    for source in ["", "plain\ntext", "é\n𝄞x = 1\n\n€", "\n\n𝄞𝄞\nab"] {
        let bounds: Vec<usize> = (0..=source.len())
            .filter(|&i| source.is_char_boundary(i))
            .collect();
        for &start in &bounds {
            for &end in bounds.iter().filter(|&&e| e >= start) {
                let location = SourceLocation {
                    line_number: 1,
                    line_position: 1,
                    offset: start as u32,
                    length: (end - start) as u32,
                };
                let wide = location.to_utf16(source);
                let back = wide.to_utf8(source);
                line!(
                    out,
                    "U {} {} {} / {} {} {}",
                    wide.line_position,
                    wide.offset,
                    wide.length,
                    back.line_position,
                    back.offset,
                    back.length
                );
            }
        }
    }
    let past = Utf16SourceLocation {
        line_number: 1,
        line_position: 1,
        offset: 1,
        length: 9,
    };
    let back = past.to_utf8("abc");
    line!(
        out,
        "U {} {} {}",
        back.line_position,
        back.offset,
        back.length
    );
}

pub fn print(out: &mut Out) {
    surfaces(out);
    texts(out);
    reports(out);
    compilation(out);
}
