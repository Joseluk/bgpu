// naga gives the offset `vec2i(1)` the type of the module-scope expression with the same number: here
// a float. Without so many of them it panics, as with `splat_offset` in textures.wgsl.
var<private> table = array<f32, 24>(0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 19.0, 20.0, 21.0, 22.0, 23.0);
@group(0) @binding(0) var t: texture_2d<f32>;
@group(0) @binding(1) var s: sampler;
@fragment fn main(@location(0) p: vec2f) -> @location(0) vec4f { return textureSample(t, s, p, vec2i(1)) + table[u32(p.x)]; }
