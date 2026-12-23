// Entry points: names that clash, members in an odd order, every interpolation, and depth.
enable dual_source_blending;
struct Varyings {
    @location(3) @interpolate(flat) c: vec2<u32>,
    @builtin(position) @invariant position: vec4<f32>,
    @location(1) @interpolate(linear, centroid) a: vec4<f32>,
    @location(0) @interpolate(perspective, sample) float4: vec4<f32>,
    @location(7) @interpolate(flat, either) either_: i32,
}
struct varyings { @location(5) x: f32, @location(2) y: f32 }

@vertex fn vs(@builtin(vertex_index) v: u32, in: varyings, @builtin(instance_index) i: u32) -> Varyings {
    var out: Varyings;
    out.c = vec2(v, i);
    out.a = vec4(in.x, in.y, 0.0, 1.0);
    if v == 1u { return Varyings(); }
    return out;
}
@vertex fn plain(@location(4) p: vec4<f32>) -> @invariant @builtin(position) vec4<f32> { return p; }

@fragment fn some(@location(0) @interpolate(perspective, sample) first: vec4<f32>, @builtin(sample_index) s: u32,
    @location(3) @interpolate(flat) third: vec2<u32>) -> @location(2) vec4<f32> { return first * f32(s + third.x); }
@fragment fn all(in: Varyings, @builtin(front_facing) front: bool, @builtin(sample_mask) mask: u32) -> @location(0) vec4<f32> {
    let p = in.position;
    return p * select(0.0, 1.0, front) + in.a * f32(mask);
}

struct Blend { @location(0) @blend_src(0) one: vec4<f32>, @location(0) @blend_src(1) two: vec4<f32> }
@fragment fn blend() -> Blend { return Blend(vec4(1.0), vec4(0.5)); }

struct Depth { @location(0) color: vec4<f32>, @builtin(frag_depth) depth: f32, @builtin(sample_mask) mask: u32 }
struct Shared { @builtin(frag_depth) depth: f32, @location(1) color: vec2<f32> }
@fragment @early_depth_test(greater_equal) fn greater(@builtin(position) p: vec4<f32>) -> Depth { return Depth(p, 1.0, 1u); }
@fragment @early_depth_test(less_equal) fn less(@builtin(position) p: vec4<f32>, @location(1) x: f32) -> @builtin(frag_depth) f32 { return p.z + x; }
@fragment @early_depth_test(unchanged) fn unchanged(@builtin(position) p: vec4<f32>) -> Shared { return Shared(p.z, p.xy); }
@fragment @early_depth_test(unchanged) fn only_depth(@builtin(position) p: vec4<f32>) -> @builtin(frag_depth) f32 { if p.x > 1.0 { discard; } return p.z; }
@fragment @early_depth_test(force) fn force() -> Shared { return Shared(0.0, vec2(1.0)); }
