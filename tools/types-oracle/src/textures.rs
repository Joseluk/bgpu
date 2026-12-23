//! Extents, texture descriptors, views, samplers and copies.

use crate::formats::{all_formats, extent, name, ASPECTS};
use crate::{line, Out};
use wgpu_types::*;

fn extents(out: &mut Out) {
    let sizes = [
        (0, 0, 0),
        (1, 1, 1),
        (3, 200, 9),
        (256, 256, 256),
        (1023, 1, 2048),
        (u32::MAX, u32::MAX, u32::MAX),
    ];
    for (width, height, depth_or_array_layers) in sizes {
        let e = Extent3d {
            width,
            height,
            depth_or_array_layers,
        };
        for dim in [
            TextureDimension::D1,
            TextureDimension::D2,
            TextureDimension::D3,
        ] {
            let tag = extent(e);
            line!(out, "X {tag} {dim:?} mips={}", e.max_mips(dim));
            for level in [0, 1, 4, 31, 40] {
                if level < 32 {
                    let mip = extent(e.mip_level_size(level, dim));
                    line!(out, "X {tag} {dim:?} {level} {mip}");
                }
            }
        }
    }
    let rects: Vec<Rect<u32>> = [0, 1, 9, 10, u32::MAX]
        .iter()
        .flat_map(|&x| {
            [0, 5, u32::MAX].map(|w| Rect {
                x,
                y: x / 2,
                w,
                h: 7,
            })
        })
        .collect();
    for a in &rects {
        for b in &rects {
            let r = a.intersect(b).map(|r| [r.x, r.y, r.w, r.h]);
            line!(out, "X rect {r:?}");
        }
    }
    let deep = Origin2d::ZERO.to_3d(4);
    let flat = Origin3d { x: 1, y: 2, z: 3 }.to_2d();
    line!(
        out,
        "X ({}, {}, {}) ({}, {})",
        deep.x,
        deep.y,
        deep.z,
        flat.x,
        flat.y
    );
    let zero = Origin3d::ZERO;
    line!(
        out,
        "X ({}, {}, {}) {}",
        zero.x,
        zero.y,
        zero.z,
        extent(Extent3d::default())
    );
}

fn descriptor(
    format: TextureFormat,
    dimension: TextureDimension,
    size: (u32, u32, u32),
    mips: u32,
    samples: u32,
) -> TextureDescriptor<(), Vec<TextureFormat>> {
    TextureDescriptor {
        label: (),
        size: Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: size.2,
        },
        mip_level_count: mips,
        sample_count: samples,
        dimension,
        format,
        usage: TextureUsages::COPY_DST,
        view_formats: Vec::new(),
        texture_binding_view_dimension: None,
    }
}

fn textures(out: &mut Out) {
    for format in [
        TextureFormat::Rgba8Unorm,
        TextureFormat::Bc1RgbaUnorm,
        TextureFormat::Depth32FloatStencil8,
        TextureFormat::NV12,
    ] {
        for dimension in [
            TextureDimension::D1,
            TextureDimension::D2,
            TextureDimension::D3,
        ] {
            for size in [(64, 64, 1), (60, 36, 6), (13, 7, 12)] {
                for (mips, samples) in [(1, 1), (4, 1), (1, 4)] {
                    let d = descriptor(format, dimension, size, mips, samples);
                    let tag = format!("T {} {dimension:?} {size:?} {mips} {samples}", name(format));
                    line!(
                        out,
                        "{tag} layers={} footprint={} view={:?}",
                        d.array_layer_count(),
                        d.theoretical_memory_footprint(),
                        d.default_view_dimension()
                    );
                    for level in 0..5 {
                        let mip = d.mip_level_size(level).map(extent);
                        line!(out, "{tag} {level} mip={mip:?}");
                    }
                    let planes = format.planes().unwrap_or(0);
                    let plane_list: Vec<Option<u32>> = if planes == 0 {
                        vec![None]
                    } else {
                        (0..planes).map(Some).collect()
                    };
                    let level = 1.min(mips - 1);
                    for plane in plane_list {
                        line!(
                            out,
                            "{tag} {plane:?} render={} plane={}",
                            extent(d.compute_render_extent(level, plane)),
                            extent(d.plane_size(level, plane))
                        );
                    }
                }
            }
        }
    }
    use TextureViewDimension as V;
    for v in [V::D1, V::D2, V::D2Array, V::Cube, V::CubeArray, V::D3] {
        line!(out, "T view {v:?} {:?}", v.compatible_texture_dimension());
    }
    for aspect in ASPECTS {
        line!(out, "T aspect {aspect:?} {:?}", aspect.to_plane());
    }
    for plane in 0..5 {
        line!(
            out,
            "T plane {plane} {:?}",
            TextureAspect::from_plane(plane)
        );
    }
    use ComponentSwizzle as S;
    let parts = [S::Zero, S::One, S::R, S::G, S::B, S::A];
    let outer = TextureComponentSwizzle {
        r: S::B,
        g: S::One,
        b: S::Zero,
        a: S::G,
    };
    for r in parts {
        for g in parts {
            let inner = TextureComponentSwizzle { r, g, b: r, a: g };
            line!(out, "T swizzle {:?}", outer.compose(inner));
        }
    }
    let s = SamplerDescriptor::<()>::default();
    line!(
        out,
        "T sampler {:?} {:?} {:?} {:?} {:?} {:?} {} {} {:?} {} {:?}",
        s.address_mode_u,
        s.address_mode_v,
        s.address_mode_w,
        s.mag_filter,
        s.min_filter,
        s.mipmap_filter,
        s.lod_min_clamp.to_bits(),
        s.lod_max_clamp.to_bits(),
        s.compare,
        s.anisotropy_clamp,
        s.border_color
    );
    for base_mip_level in [0, 1, 3] {
        for mip_level_count in [None, Some(1), Some(4)] {
            for base_array_layer in [0, 2] {
                for array_layer_count in [None, Some(1), Some(6)] {
                    for aspect in [TextureAspect::All, TextureAspect::DepthOnly] {
                        let r = ImageSubresourceRange {
                            aspect,
                            base_mip_level,
                            mip_level_count,
                            base_array_layer,
                            array_layer_count,
                        };
                        line!(
                            out,
                            "T range {:?} {:?} {} {} {}",
                            r.mip_range(4),
                            r.layer_range(6),
                            r.is_full_resource(TextureFormat::Rgba8Unorm, 4, 6),
                            r.is_full_resource(TextureFormat::Depth24PlusStencil8, 1, 1),
                            r.is_full_resource(TextureFormat::Depth32Float, 4, 6)
                        );
                    }
                }
            }
        }
    }
}

fn copies(out: &mut Out) {
    let formats: Vec<TextureFormat> = all_formats()
        .into_iter()
        .step_by(3)
        .chain([TextureFormat::Depth24PlusStencil8, TextureFormat::NV12])
        .collect();
    let sizes = [
        (0, 0, 0),
        (1, 1, 1),
        (7, 13, 1),
        (64, 4, 3),
        (16, 16, 0),
        (u32::MAX, u32::MAX, 1),
        (0x8000_0000, 0x8000_0000, 1),
        (0x1_0001, 0x1_0001, 0x3fff_8001),
        (0x1_0000, 0x1_0000, 0x8000_0000),
    ];
    let layouts = [
        (0, None, None),
        (4, Some(256), None),
        (0, Some(16), Some(4)),
        (8, None, Some(0x8000_0000)),
        (0, Some(u32::MAX), Some(u32::MAX)),
    ];
    for &format in &formats {
        for (i, &(width, height, depth_or_array_layers)) in sizes.iter().enumerate() {
            for (j, &(offset, bytes_per_row, rows_per_image)) in layouts.iter().enumerate() {
                let layout = TexelCopyBufferLayout {
                    offset,
                    bytes_per_row,
                    rows_per_image,
                };
                let size = Extent3d {
                    width,
                    height,
                    depth_or_array_layers,
                };
                for aspect in [TextureAspect::All, TextureAspect::DepthOnly] {
                    // wgpu panics for an aspect that cannot be copied.
                    if format.block_copy_size(Some(aspect)).is_none() {
                        continue;
                    }
                    let info = layout.get_buffer_texture_copy_info(format, aspect, &size);
                    let text = match info {
                        Ok(c) => format!(
                            "{:?}",
                            [
                                c.copy_width,
                                c.copy_height,
                                c.depth_or_array_layers,
                                c.offset,
                                c.block_size_bytes,
                                c.block_width_texels,
                                c.block_height_texels,
                                c.width_blocks,
                                c.height_blocks,
                                c.row_bytes_dense,
                                c.row_stride_bytes,
                                c.image_stride_rows,
                                c.image_stride_bytes,
                                c.image_rows_dense,
                                c.image_bytes_dense,
                                c.bytes_in_copy,
                            ]
                        ),
                        Err(e) => format!("{e:?}"),
                    };
                    line!(out, "Y {} {i} {j} {aspect:?} {text}", name(format));
                }
            }
        }
    }
}

pub fn print(out: &mut Out) {
    extents(out);
    textures(out);
    copies(out);
}
