enable wgpu_binding_array;

@group(0) @binding(0) var output: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(1) var tiles: binding_array<texture_2d<f32>, 4>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    // The fourth is never bound, nor read.
    let which = (id.x / 32u + id.y / 32u) % 3u;
    textureStore(output, id.xy, textureLoad(tiles[which], vec2(0u), 0u));
}
