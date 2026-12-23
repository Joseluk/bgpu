// language: metal1.0
#include <metal_stdlib>
#include <simd/simd.h>

using metal::uint;

struct Out {
    metal::float4 position;
    metal::float3 color;
};
struct type_4 {
    metal::float2 inner[3];
};
struct type_5 {
    metal::float3 inner[3];
};

struct vs_mainInput {
};
struct vs_mainOutput {
    metal::float4 position [[position]];
    metal::float3 color [[user(loc0), center_perspective]];
};
vertex vs_mainOutput vs_main(
  uint i [[vertex_id]]
) {
    type_4 corners = type_4 {{metal::float2(0.0, 0.9), metal::float2(-0.8, -0.7), metal::float2(0.9, -0.5)}};
    type_5 colors = type_5 {{metal::float3(1.0, 0.1, 0.0), metal::float3(0.0, 1.0, 0.2), metal::float3(0.2, 0.0, 1.0)}};
    const auto _tmp = Out {metal::float4(corners.inner[i], 0.0, 1.0), colors.inner[i]};
    return vs_mainOutput { _tmp.position, _tmp.color };
}


struct fs_mainInput {
    metal::float3 color [[user(loc0), center_perspective]];
};
struct fs_mainOutput {
    metal::float4 member_1 [[color(0)]];
};
fragment fs_mainOutput fs_main(
  fs_mainInput varyings_1 [[stage_in]]
, metal::float4 position [[position]]
) {
    const Out in = { position, varyings_1.color };
    return fs_mainOutput { metal::float4(in.color, 1.0) };
}
