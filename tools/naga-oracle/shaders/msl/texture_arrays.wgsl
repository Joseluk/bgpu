// Arrays of each kind of texture and sampler, which came with different versions of Metal.
enable wgpu_binding_array;
@group(0) @binding(0) var samplers: binding_array<sampler, 4>;
@group(0) @binding(1) var textures: binding_array<texture_2d<f32>, 4>;
@group(0) @binding(2) var written: binding_array<texture_storage_2d<rgba8unorm, write>, 4>;
@group(0) @binding(3) var both: binding_array<texture_storage_2d<r32uint, read_write>, 4>;
@group(0) @binding(4) var shadows: binding_array<texture_depth_2d, 4>;
@group(0) @binding(5) var compared: binding_array<sampler_comparison, 4>;
@group(0) @binding(6) var one: texture_storage_1d<rgba16float, read_write>;
@group(0) @binding(7) var layers: texture_storage_2d_array<rg32sint, read_write>;
@group(0) @binding(8) var deep: texture_storage_3d<rgba8snorm, write>;
@group(0) @binding(9) var line: texture_1d<f32>;
@fragment fn sampled(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let i = i32(p.x);
    return textureSample(textures[i], samplers[1], p.xy) + textureSampleLevel(line, samplers[i], p.x, 0.0) + textureLoad(line, i, 0);
}
@compute @workgroup_size(2, 3, 4) fn writes(@builtin(global_invocation_id) id: vec3<u32>) {
    textureStore(written[id.x], id.xy, vec4<f32>(0.5));
    textureStore(deep, id, vec4<f32>(0.5));
}
@compute @workgroup_size(1) fn reads_and_writes(@builtin(global_invocation_id) id: vec3<u32>) {
    let v = textureLoad(both[id.z], id.xy);
    textureStore(both[id.x], id.xy, v + textureDimensions(both[1]).x);
}
@compute @workgroup_size(1) fn plain(@builtin(global_invocation_id) id: vec3<u32>) {
    textureStore(one, id.x, textureLoad(one, id.y) * f32(textureDimensions(one)));
    textureStore(layers, id.xy, id.z, textureLoad(layers, id.yx, textureNumLayers(layers) - 1u));
}
@fragment fn compares(@location(0) @interpolate(flat) i: u32, @location(1) p: vec3<f32>) -> @location(0) f32 {
    return textureSampleCompare(shadows[i], compared[i], p.xy, p.z) + textureSampleCompareLevel(shadows[2], compared[0], p.xy, p.z, vec2<i32>(1, -1));
}
