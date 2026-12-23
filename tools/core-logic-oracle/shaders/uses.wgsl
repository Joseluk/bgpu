// Entry points that use the same bindings in different ways, immediates with padding, and workgroup memory.
enable wgpu_per_vertex;

struct Immediates { a: f32, m: mat3x3f, b: vec2f }
var<immediate> im: Immediates;
@group(0) @binding(0) var<uniform> u: vec4f;
@group(0) @binding(7) var t: texture_2d<f32>;
@group(0) @binding(8) var s: sampler;
@group(0) @binding(9) var ints: texture_2d_array<i32>;
@group(3) @binding(1) var<storage, read_write> list: array<vec3f>;
@group(3) @binding(2) var stored: texture_storage_2d<rgba8unorm, write>;
var<workgroup> a: array<u32, 5>;
var<workgroup> b: vec3f;

@vertex fn vs(@location(0) p: vec4f) -> @builtin(position) vec4f { return p + u + textureLoad(t, vec2u(), 0) + im.a; }
@fragment fn fs() -> @location(0) vec4f { return textureSample(t, s, vec2f()) + im.b.xyxy + vec4f(textureLoad(ints, vec2u(), 1, 0)); }
@fragment fn fs_load() -> @location(0) vec4f { return textureLoad(t, vec2u(), 0) + im.m[1].xyzz; }
@fragment fn fs_gather() -> @location(0) vec4i { return textureGather(0, ints, s, vec2f(), 0) + vec4i(textureGather(0, t, s, vec2f())); }
@compute @workgroup_size(3, 5, 7) fn cs() { a[1] = 1; b.x = 2; list[a[0]] = b + im.a; textureStore(stored, vec2u(), vec4f()); }

struct Given { @builtin(position) p: vec4f, @location(0) @interpolate(per_vertex) v: f32 }
@fragment fn fs_per_vertex(@location(0) @interpolate(per_vertex) v: array<f32, 3>) -> @location(0) vec4f { return vec4f(v[0]); }
