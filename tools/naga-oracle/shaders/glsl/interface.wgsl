enable primitive_index;
// Inputs, outputs and everything the pipeline supplies.
struct Out {
    @builtin(position) @invariant at: vec4f,
    @location(0) a: vec4f,
    @location(1) @interpolate(flat) b: vec2u,
    @location(2) @interpolate(linear) c: f32,
    @location(3) @interpolate(perspective, centroid) d: vec3f,
    @location(4) @interpolate(perspective, sample) e: vec2f,
    @location(5) @interpolate(flat, either) f: i32,
    @location(6) @interpolate(linear, center) g: vec4f,
}
struct Flat { @builtin(position) at: vec4f, @location(0) a: vec4f }
struct In { @location(0) a: vec4f, @location(1) b: vec4<i32>, @builtin(vertex_index) v: u32 }
@vertex fn every(in: In, @location(2) c: vec2u, @builtin(instance_index) i: u32) -> Out {
    var o: Out;
    o.at = in.a + vec4f(in.b) + f32(in.v + i);
    o.b = c;
    if (i > 3u) { return o; }
    return Out(in.a, in.a, c, 1.0, in.a.xyz, in.a.xy, 3, in.a);
}
@vertex fn plain(@builtin(vertex_index) v: u32) -> Flat { return Flat(vec4f(f32(v)), vec4f(1.0)); }
@vertex fn only_position() -> @builtin(position) vec4f { return vec4f(); }
@vertex fn first(@builtin(vertex_index) v: u32) -> First { return First(vec4f(), v); }
struct First { @builtin(position) at: vec4f, @location(0) @interpolate(flat, first) a: u32 }
@fragment fn reads_first(in: First) -> @location(0) vec4f { return vec4f(f32(in.a)); }
@fragment fn reads(in: Out, @builtin(front_facing) front: bool, @builtin(sample_index) i: u32, @builtin(sample_mask) mask: u32) -> Targets {
    return Targets(in.a, vec4u(in.b, i, mask), vec4i(in.f), in.at.z, mask);
}
struct Targets { @location(0) a: vec4f, @location(2) b: vec4u, @location(3) c: vec4i, @builtin(frag_depth) depth: f32, @builtin(sample_mask) mask: u32 }
@fragment fn reads_plain(@builtin(position) at: vec4f, @location(0) a: vec4f) -> @location(1) vec4f { if (a.x < 0.0) { discard; } return a + at; }
@fragment fn nothing(@builtin(position) @invariant at: vec4f) {}
@fragment fn views(@builtin(view_index) v: u32) -> @location(0) vec4f { return vec4f(f32(v)); }
@vertex fn views_vertex(@builtin(view_index) v: u32) -> @builtin(position) vec4f { return vec4f(f32(v)); }
@fragment fn primitive(@builtin(primitive_index) v: u32) -> @location(0) vec4f { return vec4f(f32(v)); }
@compute @workgroup_size(4, 5, 6) fn ids(@builtin(global_invocation_id) a: vec3u, @builtin(local_invocation_id) b: vec3u, @builtin(local_invocation_index) c: u32, @builtin(workgroup_id) d: vec3u, @builtin(num_workgroups) e: vec3u) {
    shared_ = vec4u(a + b + d + e, c);
}
@compute @workgroup_size(1) fn subgroups(@builtin(num_subgroups) a: u32, @builtin(subgroup_id) b: u32, @builtin(subgroup_size) c: u32, @builtin(subgroup_invocation_id) d: u32) { shared_ = vec4u(a, b, c, d); }
var<workgroup> shared_: vec4u;
