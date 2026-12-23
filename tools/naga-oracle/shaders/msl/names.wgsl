// Names that clash: with Metal, with each other, and between the parts of an entry point.
struct float { half: f32, kernel: vec3<f32>, kernel_1: f32, inner: array<vec4<f32>, 3> }
struct In { @location(0) member: vec4<f32>, @location(1) varyings: f32, @builtin(vertex_index) vertex_id: u32, @builtin(instance_index) v_id: u32 }
struct Out { @builtin(position) position: vec4<f32>, @location(0) member: f32, @location(1) @interpolate(flat, first) thread: u32 }
@group(0) @binding(0) var<uniform> device: float;
@group(0) @binding(1) var<storage> clamped_lod_e: array<vec3<f32>>;
@group(0) @binding(2) var<storage, read_write> _buffer_sizes: array<float>;
var<private> threadgroup: i32 = -5;
const naga_dot_int3 = 7;
const PI = 3.14159;
const table = array<float, 2>(float(), float(1.0, vec3<f32>(2.0), 3.0, array<vec4<f32>, 3>(vec4<f32>(4.0), vec4<f32>(5.0), vec4<f32>(6.0))));
fn main_(a: In, b: In) -> float { var loop_bound = device; loop_bound.half += a.varyings + b.member.x; return loop_bound; }
fn reads(_tmp: f32) -> f32 { threadgroup += naga_dot_int3; return _tmp * clamped_lod_e[threadgroup].y + table[threadgroup].inner[1].x; }
@vertex fn vertex(a: In, @location(5) loc5: vec2<f32>, @location(6) member: vec3<u32>) -> Out {
    let _tmp = reads(f32(a.vertex_id + a.v_id));
    let x = main_(a, a);
    return Out(a.member + loc5.xyxy, x.half + _tmp, member.x);
}
@fragment fn fragment(input: Out, @builtin(front_facing) front: bool, @builtin(sample_index) s: u32, @builtin(sample_mask) m: u32) -> @location(0) vec4<f32> {
    if !front { discard; }
    _buffer_sizes[s].half = input.member;
    return vec4<f32>(f32(m), f32(input.thread), input.position.xy);
}
@fragment fn nothing(input: Out) { _ = input.position; }
@fragment fn mask() -> @builtin(sample_mask) u32 { return 3u; }
@fragment fn depth(@builtin(position) p: vec4<f32>) -> @builtin(frag_depth) f32 { return p.z; }
