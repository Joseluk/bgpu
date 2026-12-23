@group(0) @binding(0) var t: texture_storage_2d<bgra8unorm, write>;
@compute @workgroup_size(1) fn main() { textureStore(t, vec2u(0u), vec4f(1.0)); }
@compute @workgroup_size(1) fn other() {}
