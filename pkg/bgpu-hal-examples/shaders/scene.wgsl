struct Immediates {
    offset: vec2<f32>,
    scale: f32,
    depth: f32,
}
var<immediate> im: Immediates;

struct Tint { color: vec4<f32> }
@group(0) @binding(0) var<uniform> tint: Tint;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var sam: sampler;

struct In {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) shift: vec2<f32>,
    @builtin(instance_index) instance: u32,
}

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) instance: u32,
}

@vertex
fn vs_main(in: In) -> Out {
    let p = (in.position + in.shift) * im.scale + im.offset;
    return Out(vec4(p, im.depth + 0.1 * f32(in.instance), 1.0), in.uv, in.instance);
}

override BIAS: f32 = 0.0;

@fragment
fn fs_main(in: Out) -> @location(0) vec4<f32> {
    let texel = textureSample(tex, sam, in.uv * 3.0);
    let shade = 1.0 - 0.25 * f32(in.instance);
    return vec4(texel.rgb * tint.color.rgb * shade + BIAS, tint.color.a);
}
