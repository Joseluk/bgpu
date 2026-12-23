//! The shaders and labels of wgpu-core's `indirect_validation` and `timestamp_normalization`, copied from there.

pub const VALIDATE_DRAW: &str = include_str!("validate_draw.wgsl");
pub const COMMON: &str = include_str!("common.wgsl");
pub const TIMESTAMP_NORMALIZATION: &str = include_str!("timestamp_normalization.wgsl");

pub fn dispatch_shader(max_compute_workgroups_per_dimension: u32) -> String {
    format!(
        "
            @group(0) @binding(0)
            var<storage, read_write> dst: array<u32, 6>;
            @group(1) @binding(0)
            var<storage, read> src: array<u32>;
            struct OffsetPc {{
                inner: u32,
            }}
            var<immediate> offset: OffsetPc;

            @compute @workgroup_size(1)
            fn main() {{
                let src = vec3(src[offset.inner], src[offset.inner + 1], src[offset.inner + 2]);
                let max_compute_workgroups_per_dimension = {max_compute_workgroups_per_dimension}u;
                if (
                    src.x > max_compute_workgroups_per_dimension ||
                    src.y > max_compute_workgroups_per_dimension ||
                    src.z > max_compute_workgroups_per_dimension
                ) {{
                    dst = array(0u, 0u, 0u, 0u, 0u, 0u);
                }} else {{
                    dst = array(src.x, src.y, src.z, src.x, src.y, src.z);
                }}
            }}
        "
    )
}

pub fn trace_rays_shader([max_x, max_y, max_z]: [u32; 3], max_total: u32) -> String {
    format!(
        "
                @group(0) @binding(0)
                var<storage, read_write> dst: array<u32, 3>;
                @group(1) @binding(0)
                var<storage, read> src: array<u32>;
                struct OffsetPc {{
                    inner: u32,
                }}
                var<immediate> offset: OffsetPc;

                @compute @workgroup_size(1)
                fn main() {{
                    let src = vec3(src[offset.inner], src[offset.inner + 1], src[offset.inner + 2]);
                    let max_total = {max_total}u;
                    var valid = all(src <= vec3({max_x}u, {max_y}u, {max_z}u));
                    // Check `src.x * src.y * src.z <= max_total` without overflowing.
                    if (valid && src.x != 0u) {{
                        valid = src.y <= max_total / src.x;
                    }}
                    if (valid && src.x * src.y != 0u) {{
                        valid = src.z <= max_total / (src.x * src.y);
                    }}
                    if (valid) {{
                        dst = array(src.x, src.y, src.z);
                    }} else {{
                        dst = array(0u, 0u, 0u);
                    }}
                }}
            "
    )
}

/// Every label that names a kind of validation has `{name}`.
pub const DISPATCH_LABELS: &[&str] = &[
    "(wgpu internal) Indirect dispatch validation source bind group layout",
    "(wgpu internal) Indirect dispatch validation source bind group",
    "(wgpu internal) Indirect {name} validation shader module",
    "(wgpu internal) Indirect {name} validation destination bind group layout",
    "(wgpu internal) Indirect {name} validation pipeline layout",
    "(wgpu internal) Indirect {name} validation pipeline",
    "(wgpu internal) Indirect {name} validation destination buffer",
    "(wgpu internal) Indirect {name} validation destination bind group",
];
pub const DRAW_LABELS: &[&str] = &[
    "(wgpu internal) Indirect draw validation metadata bind group layout",
    "(wgpu internal) Indirect draw validation source bind group layout",
    "(wgpu internal) Indirect draw validation destination bind group layout",
    "(wgpu internal) Indirect draw validation pipeline layout",
    "(wgpu internal) Indirect draw validation source bind group",
    "(wgpu internal) Indirect draw validation destination buffer",
    "(wgpu internal) Indirect draw validation metadata buffer",
    "(wgpu internal) Indirect draw validation pass",
    "(wgpu internal) Indirect draw validation shader module",
    "(wgpu internal) Indirect draw validation pipeline",
];
pub const TIMESTAMP_LABELS: &[&str] = &[
    "(wgpu internal) Timestamp Normalization Bind Group Layout",
    "(wgpu internal) Timestamp normalizer shader module",
    "(wgpu internal) Timestamp normalizer pipeline layout",
    "(wgpu internal) Timestamp normalizer pipeline",
    "(wgpu internal) Timestamp normalization pass",
];
