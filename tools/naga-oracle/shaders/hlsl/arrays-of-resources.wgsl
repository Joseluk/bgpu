enable wgpu_binding_array;
@group(0) @binding(0) var textures: binding_array<texture_2d<f32>>;
@group(0) @binding(1) var some: binding_array<texture_2d_array<f32>, 4>;
@group(1) @binding(2) var samplers: binding_array<sampler, 3>;
@group(1) @binding(3) var compare: binding_array<sampler_comparison>;
@group(0) @binding(6) var depths: binding_array<texture_depth_2d, 2>;
@group(2) @binding(4) var writes: binding_array<texture_storage_2d<rgba8unorm, write>, 2>;
@group(2) @binding(5) var alone: sampler;
@group(1) @binding(6) var alone_compare: sampler_comparison;
struct Index { i: u32 }
@group(3) @binding(0) var<uniform> index: Index;
@fragment fn main(@location(0) @interpolate(flat) varying_: u32, @location(1) uv: vec2<f32>) -> @location(0) vec4<f32> {
    var c = textureSample(textures[varying_], samplers[varying_], uv);
    c += textureSample(textures[index.i], samplers[index.i], uv) + textureSample(some[2], samplers[1], uv, 3);
    c.x += textureSampleCompare(depths[varying_], compare[varying_ + 1u], uv, 0.5) + textureSampleCompareLevel(depths[0], compare[0], uv, 0.5);
    c += textureSample(textures[0], alone, uv) + textureSampleLevel(textures[0], alone, uv, 0.0);
    c.y += textureSampleCompare(depths[1], alone_compare, uv, 0.5);
    textureStore(writes[varying_], vec2(1, 2), c);
    return c + vec4(vec2<f32>(textureDimensions(textures[varying_])), 0.0, f32(textureNumLevels(some[index.i])));
}
