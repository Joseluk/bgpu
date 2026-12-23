// Every way to sample, load, store and ask, with textures of every shape.
@group(0) @binding(0) var s: sampler;
@group(0) @binding(1) var cs: sampler_comparison;
@group(0) @binding(2) var t1: texture_1d<f32>;
@group(0) @binding(3) var t2: texture_2d<f32>;
@group(0) @binding(4) var t2a: texture_2d_array<f32>;
@group(0) @binding(5) var t3: texture_3d<f32>;
@group(0) @binding(6) var tc: texture_cube<f32>;
@group(0) @binding(7) var tca: texture_cube_array<f32>;
@group(0) @binding(8) var ms: texture_multisampled_2d<u32>;
@group(0) @binding(9) var d2: texture_depth_2d;
@group(0) @binding(10) var d2a: texture_depth_2d_array;
@group(0) @binding(11) var dc: texture_depth_cube;
@group(0) @binding(12) var dca: texture_depth_cube_array;
@group(0) @binding(13) var dms: texture_depth_multisampled_2d;
@group(0) @binding(14) var i2: texture_2d<i32>;
@group(1) @binding(0) var w1: texture_storage_1d<rgba8unorm, write>;
@group(1) @binding(1) var w2: texture_storage_2d<rg32float, read_write>;
@group(1) @binding(2) var w2a: texture_storage_2d_array<rgba16sint, read>;
@group(1) @binding(3) var w3: texture_storage_3d<r32uint, read_write>;
@group(1) @binding(4) var r1: texture_storage_1d<r32float, read>;
@group(1) @binding(5) var a2: texture_storage_2d<r32sint, atomic>;

fn through(t: texture_2d<f32>, w: sampler, at: vec2f) -> vec4f { return textureSample(t, w, at); }
fn stored(t: texture_storage_2d<rg32float, read_write>, at: vec2i) -> vec4f { return textureLoad(t, at); }

@fragment fn sampled(@location(0) p: vec4f, @location(1) @interpolate(flat) n: vec2u) -> @location(0) vec4f {
    var r = through(t2, s, p.xy) + textureSample(t1, s, p.x) + textureSample(t2a, s, p.xy, n.x) + textureSample(t2a, s, p.xy, i32(n.y));
    r += textureSample(t3, s, p.xyz) + textureSample(tc, s, p.xyz) + textureSample(tca, s, p.xyz, n.x);
    r += textureSample(t2, s, p.xy, vec2i(1, -2)) + textureSample(t3, s, p.xyz, vec3i(1, 2, 3)) + textureSample(t2a, s, p.xy, 1, vec2i(3, 1));
    r += textureSampleBias(t2, s, p.xy, 1.5) + textureSampleBias(t2a, s, p.xy, n.x, 1.5, vec2i(3, 1)) + textureSampleBias(tca, s, p.xyz, 2, p.w);
    r += textureSampleLevel(t1, s, p.x, 0.0) + textureSampleLevel(t2, s, p.xy, p.z) + textureSampleLevel(t2a, s, p.xy, 1, 2.0, vec2i(1, 1)) + textureSampleLevel(tca, s, p.xyz, 1, p.w);
    r += textureSampleGrad(t2, s, p.xy, p.zw, p.xy) + textureSampleGrad(t3, s, p.xyz, p.xyz, p.xyz, vec3i(1, 1, 2)) + textureSampleGrad(tc, s, p.xyz, p.xyz, p.xyz);
    r += textureGather(1, t2, s, p.xy) + textureGather(2, t2a, s, p.xy, 3, vec2i(1, 2)) + textureGather(0, tc, s, p.xyz) + textureGather(3, tca, s, p.xyz, 1);
    return r + textureSampleBaseClampToEdge(t2, s, p.xy);
}
@fragment fn compared(@location(0) p: vec4f, @location(1) @interpolate(flat) n: vec2u) -> @location(0) vec4f {
    var r = textureSampleCompare(d2, cs, p.xy, p.z) + textureSampleCompare(d2, cs, p.xy, p.z, vec2i(1, 2)) + textureSampleCompare(d2a, cs, p.xy, 1, p.z);
    r += textureSampleCompare(dc, cs, p.xyz, p.w) + textureSampleCompare(dca, cs, p.xyz, n.x, p.w);
    return vec4f(r) + textureGatherCompare(d2, cs, p.xy, p.z) + textureGatherCompare(d2a, cs, p.xy, 2, p.z, vec2i(1, 2)) + textureGatherCompare(dca, cs, p.xyz, 2, p.w);
}
@fragment fn compared_offset(@location(0) p: vec4f) -> @location(0) vec4f { return vec4f(textureSampleCompare(d2a, cs, p.xy, 1, p.z, vec2i(1, 2))); }
@fragment fn compared_level(@location(0) p: vec4f) -> @location(0) vec4f {
    var r = textureSampleCompareLevel(d2, cs, p.xy, p.z) + textureSampleCompareLevel(d2a, cs, p.xy, 1, p.z) + textureSampleCompareLevel(d2a, cs, p.xy, 1, p.z, vec2i(1, 2));
    return vec4f(r + textureSampleCompareLevel(dc, cs, p.xyz, p.w));
}
@fragment fn compared_level_cube_array(@location(0) p: vec4f) -> @location(0) vec4f { return vec4f(textureSampleCompareLevel(dca, cs, p.xyz, 1, p.w)); }
@fragment fn depth(@location(0) p: vec4f) -> @location(0) vec4f {
    var r = textureSample(d2, s, p.xy) + textureSample(d2a, s, p.xy, 1) + textureSample(dc, s, p.xyz) + textureSample(dca, s, p.xyz, 1);
    r += textureSampleLevel(d2, s, p.xy, 1) + textureSampleLevel(d2a, s, p.xy, 1, 0) + textureSampleLevel(dc, s, p.xyz, 2) + textureSampleLevel(dca, s, p.xyz, 1, 0);
    return vec4f(r) + textureGather(d2, s, p.xy) + textureGather(d2a, s, p.xy, 1);
}
@fragment fn splat_offset(@location(0) p: vec4f) -> @location(0) vec4f { return textureSample(t2, s, p.xy, vec2i(1)) + textureSample(t2, s, p.xy, vec2i()); }
@fragment fn gather_cube_offset(@location(0) p: vec4f) -> @builtin(frag_depth) f32 { return dpdx(p.x) + dpdyFine(p.y) + fwidthCoarse(p.z) + dpdxCoarse(p.x) + dpdy(p.x) + fwidth(p.x) + dpdxFine(p.x) + dpdyCoarse(p.x) + fwidthFine(p.x); }

@compute @workgroup_size(1) fn loads(@builtin(global_invocation_id) id: vec3u) {
    let i = vec3i(id);
    var r = textureLoad(t1, i.x, 0) + textureLoad(t1, id.x, id.y) + textureLoad(t2, id.xy, id.z) + textureLoad(t2, i.xy, 1) + textureLoad(t2a, id.xy, id.z, 0) + textureLoad(t3, i, i.x);
    r += vec4f(textureLoad(ms, id.xy, id.z)) + vec4f(textureLoad(ms, i.xy, 1)) + vec4f(textureLoad(i2, i.xy, 0));
    textureStore(w1, id.x, r);
    textureStore(w1, i.x, r);
    textureStore(w2, id.xy, stored(w2, i.xy) + vec4f(textureLoad(w2a, i.xy, id.z)));
    textureStore(w3, i, vec4u(textureLoad(w3, id)) + vec4u(textureLoad(r1, i.x)));
}
@compute @workgroup_size(1) fn sizes() {
    var n = textureDimensions(t1) + textureDimensions(t1, 1) + textureDimensions(w1) + textureDimensions(r1);
    var v = textureDimensions(t2) + textureDimensions(t2, n) + textureDimensions(t2a, 1) + textureDimensions(tc) + textureDimensions(tca, 2) + textureDimensions(ms) + textureDimensions(d2a) + textureDimensions(dms) + textureDimensions(w2) + textureDimensions(w2a);
    var w = textureDimensions(t3) + textureDimensions(t3, 1) + textureDimensions(w3);
    n += textureNumLayers(t2a) + textureNumLayers(tca) + textureNumLayers(d2a) + textureNumLayers(dca) + textureNumLayers(w2a);
    textureStore(w1, 0, vec4f(f32(n), vec3f(w) * f32(v.x)));
}
@compute @workgroup_size(1) fn levels() { textureStore(w1, 0, vec4f(f32(textureNumLevels(t2) + textureNumLevels(t1) + textureNumLevels(dca)))); }
@compute @workgroup_size(1) fn samples() { textureStore(w1, 0, vec4f(f32(textureNumSamples(ms) + textureNumSamples(dms)))); }
@compute @workgroup_size(1) fn atomics(@builtin(local_invocation_id) id: vec3u) {
    textureAtomicAdd(a2, id.xy, 1);
    textureAtomicMax(a2, vec2i(id.xy), 1);
    textureAtomicMin(a2, id.xy, 1);
    textureAtomicAnd(a2, id.xy, 1);
    textureAtomicOr(a2, id.xy, 1);
    textureAtomicXor(a2, id.xy, 1);
}
@compute @workgroup_size(1) fn nested_atomics(@builtin(local_invocation_id) id: vec3u) { if (id.x > 1u) { textureAtomicAdd(a2, id.xy, 1); } }
@fragment fn two_samplers(@location(0) p: vec4f) -> @location(0) vec4f { return textureSample(t2, s, p.xy) + textureSample(t2, s2, p.xy); }
@group(0) @binding(15) var s2: sampler;
