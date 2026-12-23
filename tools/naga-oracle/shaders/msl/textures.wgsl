// Every way to read textures.
@group(0) @binding(0) var s: sampler;
@group(0) @binding(1) var c: sampler_comparison;
@group(0) @binding(2) var t1: texture_1d<f32>;
@group(0) @binding(3) var t2: texture_2d<f32>;
@group(0) @binding(4) var t2a: texture_2d_array<f32>;
@group(0) @binding(5) var t3: texture_3d<f32>;
@group(0) @binding(6) var tc: texture_cube<f32>;
@group(0) @binding(7) var tca: texture_cube_array<f32>;
@group(0) @binding(8) var tm: texture_multisampled_2d<f32>;
@group(0) @binding(9) var d2: texture_depth_2d;
@group(0) @binding(10) var d2a: texture_depth_2d_array;
@group(0) @binding(11) var dc: texture_depth_cube;
@group(0) @binding(12) var dca: texture_depth_cube_array;
@group(0) @binding(13) var dm: texture_depth_multisampled_2d;
@group(0) @binding(14) var i2: texture_2d<i32>;
@group(0) @binding(15) var u3: texture_3d<u32>;
fn samples(p: vec4<f32>, i: i32) -> vec4<f32> {
    var r = textureSample(t1, s, p.x) + textureSample(t2, s, p.xy, vec2<i32>(1, 2)) + textureSample(t2a, s, p.xy, i) + textureSample(t3, s, p.xyz, vec3<i32>(1)) + textureSample(tc, s, p.xyz) + textureSample(tca, s, p.xyz, i);
    r += textureSampleBias(t2, s, p.xy, 1.0) + textureSampleBias(tca, s, p.xyz, i, p.w) + textureSampleLevel(t3, s, p.xyz, p.w) + textureSampleLevel(t2a, s, p.xy, i, 2.0, vec2<i32>(-1));
    r += textureSampleGrad(t2, s, p.xy, p.zw, p.yx) + textureSampleGrad(t3, s, p.xyz, p.yzw, p.zyx) + textureSampleGrad(tc, s, p.xyz, p.yzw, p.zyx);
    r += textureSampleBaseClampToEdge(t2, s, p.xy);
    r.x += textureSample(d2, s, p.xy) + textureSample(d2a, s, p.xy, i) + textureSampleLevel(dc, s, p.xyz, i) + textureSampleLevel(dca, s, p.xyz, i, 1);
    r.y += textureSampleCompare(d2, c, p.xy, p.z) + textureSampleCompare(d2a, c, p.xy, i, p.z) + textureSampleCompareLevel(dc, c, p.xyz, p.w) + textureSampleCompare(dca, c, p.xyz, i, p.w);
    r += textureGather(0, t2, s, p.xy) + textureGather(1, t2, s, p.xy) + textureGather(2, t2, s, p.xy, vec2<i32>(3)) + textureGather(3, tc, s, p.xyz) + textureGather(2, t2a, s, p.xy, i) + textureGather(1, tca, s, p.xyz, i);
    r += textureGather(d2, s, p.xy) + textureGatherCompare(d2, c, p.xy, p.z) + textureGatherCompare(d2a, c, p.xy, i, p.z, vec2<i32>(1)) + textureGatherCompare(dc, c, p.xyz, p.w);
    return r + dpdx(p) + dpdyCoarse(p) + fwidthFine(p);
}
fn loads(p: vec2<i32>, l: i32) -> vec4<f32> {
    var r = textureLoad(t1, p.x, l) + textureLoad(t2, p, l) + textureLoad(t2a, p, l, l + 1) + textureLoad(t3, p.xyx, 0) + textureLoad(tm, p, l);
    r.x += textureLoad(d2, p, l) + textureLoad(d2a, p, l, 0) + textureLoad(dm, vec2<u32>(p), l);
    r += vec4<f32>(textureLoad(i2, p, l)) + vec4<f32>(textureLoad(u3, vec3<u32>(1u), l));
    return r;
}
fn sizes(l: u32) -> vec3<u32> {
    var r = textureDimensions(t3, l) + textureDimensions(t3);
    r += vec3<u32>(textureDimensions(t2, l) + textureDimensions(t2a) + textureDimensions(tc, 1) + textureDimensions(tca) + textureDimensions(tm) + textureDimensions(d2a, 2), textureDimensions(t1) + textureDimensions(t1, l));
    r.x += textureNumLevels(t2) + textureNumLevels(dca) + textureNumLayers(t2a) + textureNumLayers(dca) + textureNumSamples(tm) + textureNumSamples(dm);
    return r;
}
@fragment fn main(@builtin(position) p: vec4<f32>, @location(0) @interpolate(flat) i: i32, @location(1) @interpolate(linear, centroid) a: f32, @location(2) @interpolate(perspective, sample) b: f32, @location(3) @interpolate(linear, sample) d: f32, @location(4) @interpolate(perspective, centroid) e: f32) -> @location(1) vec4<f32> {
    return samples(p, i) * loads(vec2<i32>(p.xy), i) + vec4<f32>(vec4<u32>(sizes(u32(i)), 1u)) + a + b + d + e;
}
