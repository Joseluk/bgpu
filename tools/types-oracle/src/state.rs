//! Constants, vertex formats and the state of a render pipeline.

use crate::{line, Out};
use wgpu_types::*;

fn vertex_formats() -> Vec<VertexFormat> {
    use VertexFormat::*;
    vec![
        Uint8,
        Uint8x2,
        Uint8x4,
        Sint8,
        Sint8x2,
        Sint8x4,
        Unorm8,
        Unorm8x2,
        Unorm8x4,
        Snorm8,
        Snorm8x2,
        Snorm8x4,
        Uint16,
        Uint16x2,
        Uint16x4,
        Sint16,
        Sint16x2,
        Sint16x4,
        Unorm16,
        Unorm16x2,
        Unorm16x4,
        Snorm16,
        Snorm16x2,
        Snorm16x4,
        Float16,
        Float16x2,
        Float16x4,
        Float32,
        Float32x2,
        Float32x3,
        Float32x4,
        Uint32,
        Uint32x2,
        Uint32x3,
        Uint32x4,
        Sint32,
        Sint32x2,
        Sint32x3,
        Sint32x4,
        Float64,
        Float64x2,
        Float64x3,
        Float64x4,
        Unorm10_10_10_2,
        Unorm8x4Bgra,
        Snorm10_10_10_2,
    ]
}

// The deprecated `VERTEX_STRIDE_ALIGNMENT` is part of what the port offers.
#[allow(deprecated)]
fn constants(out: &mut Out) {
    line!(
        out,
        "C {} {} {} {} {} {} {} {} {} {} {} {}",
        COPY_BYTES_PER_ROW_ALIGNMENT,
        QUERY_RESOLVE_BUFFER_ALIGNMENT,
        COPY_BUFFER_ALIGNMENT,
        MAP_ALIGNMENT,
        VERTEX_ALIGNMENT,
        VERTEX_STRIDE_ALIGNMENT,
        IMMEDIATE_DATA_ALIGNMENT,
        STORAGE_BINDING_SIZE_ALIGNMENT,
        QUERY_SET_MAX_QUERIES,
        QUERY_SIZE,
        MINIMUM_SUBGROUP_MIN_SIZE,
        MAXIMUM_SUBGROUP_MAX_SIZE
    );
    line!(
        out,
        "C {AABB_GEOMETRY_MIN_STRIDE} {TRANSFORM_BUFFER_ALIGNMENT} {INSTANCE_BUFFER_ALIGNMENT}"
    );
    for color in [
        Color::TRANSPARENT,
        Color::BLACK,
        Color::WHITE,
        Color::RED,
        Color::GREEN,
        Color::BLUE,
        Color::default(),
    ] {
        let bits = [color.r, color.g, color.b, color.a].map(f64::to_bits);
        line!(out, "C color {bits:?}");
    }
    for f in vertex_formats() {
        use VertexFormat as V;
        // Both panic for the formats that an acceleration structure cannot be built from.
        let built_from = matches!(
            f,
            V::Float16x2 | V::Snorm16x2 | V::Float32x3 | V::Float32x2 | V::Float16x4 | V::Snorm16x4
        );
        let stride = built_from.then(|| f.min_acceleration_structure_vertex_stride());
        let alignment = built_from.then(|| f.acceleration_structure_stride_alignment());
        line!(
            out,
            "V {f:?} size={} stride={stride:?} alignment={alignment:?}",
            f.size()
        );
    }
}

fn pipeline_state(out: &mut Out) {
    use BlendFactor as F;
    let factors = [
        F::Zero,
        F::One,
        F::Src,
        F::OneMinusSrc,
        F::SrcAlpha,
        F::OneMinusSrcAlpha,
        F::Dst,
        F::OneMinusDst,
        F::DstAlpha,
        F::OneMinusDstAlpha,
        F::SrcAlphaSaturated,
        F::Constant,
        F::OneMinusConstant,
        F::Src1,
        F::OneMinusSrc1,
        F::Src1Alpha,
        F::OneMinusSrc1Alpha,
    ];
    for (i, f) in factors.iter().enumerate() {
        let component = BlendComponent {
            src_factor: *f,
            ..BlendComponent::default()
        };
        let other = BlendComponent {
            dst_factor: *f,
            ..BlendComponent::default()
        };
        line!(
            out,
            "R factor {i} {} {} {} {}",
            f.uses_second_blend_source(),
            f.uses_source_alpha(),
            component.uses_constant(),
            other.uses_constant()
        );
    }
    for (i, blend) in [
        BlendState::REPLACE,
        BlendState::ALPHA_BLENDING,
        BlendState::PREMULTIPLIED_ALPHA_BLENDING,
        BlendState::ADDITIVE,
    ]
    .iter()
    .enumerate()
    {
        for c in [blend.color, blend.alpha] {
            line!(
                out,
                "R blend {i} {:?} {:?} {:?}",
                c.src_factor,
                c.dst_factor,
                c.operation
            );
        }
    }
    let target = ColorTargetState::from(TextureFormat::Rgba8Unorm);
    line!(
        out,
        "R target {} {}",
        target.blend.is_none(),
        target.write_mask.bits()
    );
    for t in [
        PrimitiveTopology::PointList,
        PrimitiveTopology::LineList,
        PrimitiveTopology::LineStrip,
        PrimitiveTopology::TriangleList,
        PrimitiveTopology::TriangleStrip,
    ] {
        line!(
            out,
            "R topology {t:?} {} {}",
            t.is_strip(),
            t.is_triangles()
        );
    }
    let p = PrimitiveState::default();
    line!(
        out,
        "R primitive {:?} {:?} {:?} {:?} {} {:?} {}",
        p.topology,
        p.strip_index_format,
        p.front_face,
        p.cull_mode,
        p.unclipped_depth,
        p.polygon_mode,
        p.conservative
    );
    let m = MultisampleState::default();
    line!(
        out,
        "R multisample {} {} {}",
        m.count,
        m.mask,
        m.alpha_to_coverage_enabled
    );
    line!(
        out,
        "R index {} {} {:?}",
        IndexFormat::Uint16.byte_size(),
        IndexFormat::Uint32.byte_size(),
        IndexFormat::default()
    );

    use CompareFunction as C;
    use StencilOperation as S;
    let compares = [
        C::Never,
        C::Less,
        C::Equal,
        C::LessEqual,
        C::Greater,
        C::NotEqual,
        C::GreaterEqual,
        C::Always,
    ];
    let operations = [S::Keep, S::Replace, S::Invert];
    let mut faces = Vec::new();
    for (c, &compare) in compares.iter().enumerate() {
        line!(out, "R compare {c} {}", compare.needs_ref_value());
    }
    for compare in [C::Never, C::Less, C::Always] {
        for fail_op in operations {
            for depth_fail_op in operations {
                for pass_op in operations {
                    faces.push(StencilFaceState {
                        compare,
                        fail_op,
                        depth_fail_op,
                        pass_op,
                    });
                }
            }
        }
    }
    for (i, face) in faces.iter().enumerate() {
        line!(
            out,
            "R face {i} {} {}",
            face.needs_ref_value(),
            face.is_read_only()
        );
    }
    for (i, &front) in faces.iter().enumerate().step_by(4) {
        for (j, &back) in faces.iter().enumerate().step_by(5) {
            for (read_mask, write_mask) in [(0, 0), (1, 0), (0, 1)] {
                let s = StencilState {
                    front,
                    back,
                    read_mask,
                    write_mask,
                };
                line!(
                    out,
                    "R stencil {i},{j},{read_mask},{write_mask} {} {} {} {} {}",
                    s.is_enabled(),
                    s.needs_ref_value(),
                    s.is_read_only(None),
                    s.is_read_only(Some(Face::Front)),
                    s.is_read_only(Some(Face::Back))
                );
            }
        }
    }
    for (constant, slope_scale) in [(0, 0.0), (1, 0.0), (0, 0.5), (0, -0.0), (-1, 1.0)] {
        let bias = DepthBiasState {
            constant,
            slope_scale,
            clamp: 0.0,
        };
        line!(
            out,
            "R bias {constant},{} {} {}",
            slope_scale.to_bits(),
            bias.is_enabled(),
            bias == DepthBiasState::default()
        );
    }
    for write in [None, Some(false), Some(true)] {
        for compare in [None, Some(C::Always), Some(C::Less)] {
            let d = DepthStencilState {
                format: TextureFormat::Depth24PlusStencil8,
                depth_write_enabled: write,
                depth_compare: compare,
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            };
            line!(
                out,
                "R depth {write:?} {compare:?} {} {} {}",
                d.is_depth_enabled(),
                d.is_depth_read_only(),
                d.is_stencil_read_only(None)
            );
        }
    }
    let load: [LoadOp<u32>; 3] = [
        LoadOp::Clear(1),
        LoadOp::Load,
        LoadOp::DontCare(unsafe { LoadOpDontCare::enabled() }),
    ];
    for a in &load {
        for b in load {
            line!(out, "R load {}", a.eq_variant(b));
        }
    }
    let direct = DrawIndirectArgs {
        vertex_count: 3,
        instance_count: 0x0102_0304,
        first_vertex: 5,
        first_instance: u32::MAX,
    };
    let indexed = DrawIndexedIndirectArgs {
        index_count: 6,
        instance_count: 1,
        first_index: 2,
        base_vertex: -7,
        first_instance: 9,
    };
    let dispatch = DispatchIndirectArgs { x: 1, y: 2, z: 3 };
    line!(out, "R indirect {:?}", direct.as_bytes());
    line!(out, "R indirect {:?}", indexed.as_bytes());
    line!(out, "R indirect {:?}", dispatch.as_bytes());
}

pub fn print(out: &mut Out) {
    constants(out);
    pipeline_state(out);
}
