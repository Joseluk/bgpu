// An external texture is four bindings for Vulkan: three planes and the parameters. naga does not write the reads of
// `texture_external` as SPIR-V yet, so this names the bindings themselves, with the numbers they get in the layout.
struct Params {
    to_rgb: mat4x4<f32>,
    rest: array<vec4<f32>, 9>,
}

@group(0) @binding(0) var output: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(1) var luma: texture_2d<f32>;
@group(0) @binding(2) var chroma: texture_2d<f32>;
@group(0) @binding(3) var unused: texture_2d<f32>;
@group(0) @binding(4) var<uniform> params: Params;
@group(0) @binding(5) var sam: sampler;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(textureDimensions(output));
    let y = textureSampleLevel(luma, sam, at, 0.0).r;
    let uv = textureSampleLevel(chroma, sam, at, 0.0).rg;
    let same = textureLoad(unused, vec2(0u), 0u).g;
    textureStore(output, id.xy, vec4((params.to_rgb * vec4(y, uv, 1.0)).rgb + same * 0.1, 1.0));
}
