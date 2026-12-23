enable wgpu_int16;
@group(0) @binding(0) var<storage, read_write> out: vec4f;
@group(0) @binding(1) var<storage, read_write> small: array<i16, 4>;
fn same(x: vec3f) -> vec3f { return bitcast<vec3f>(x); }
@compute @workgroup_size(1) fn main() {
    let i = vec4i(out);
    let u = vec4u(out);
    var r = bitcast<vec4f>(i) + bitcast<vec4f>(u) + vec4f(bitcast<vec4i>(out)) + vec4f(bitcast<vec4u>(out)) + bitcast<f32>(i.x) + bitcast<f32>(u.x);
    r += vec4f(bitcast<vec4i>(u)) + vec4f(bitcast<vec4u>(i)) + f32(bitcast<i32>(r.x)) + f32(bitcast<u32>(r.x)) + f32(bool(r.x)) + vec4f(vec4<bool>(u));
    let all_nan = all(r != r) || any(same(r.xyz) == r.zyx);
    r = vec4f(r.xy, f32(all_nan), 1.0) * mat4x4f(r, r, r, r) + r.wzyx + vec4f(r.xxx, r[i.x]);
    out = r;
}
@compute @workgroup_size(1) fn shorts() { let v = vec2<i16>(small[0], small[1]); let w = vec3<u16>(1, 2, u16(v.x)); small[2] = v.x + i16(w.y) + i16(-7); }
