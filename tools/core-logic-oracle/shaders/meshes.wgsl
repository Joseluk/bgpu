// Task and mesh shaders that do not fit each other or the fragment shader.
enable wgpu_mesh_shader;
enable primitive_index;

struct Payload { a: vec4f, b: u32 }
struct Other { a: vec4f }
var<task_payload> payload: Payload;
var<task_payload> other: Other;
var<workgroup> scratch: array<vec4f, 9>;

@task @payload(payload) @workgroup_size(2, 1, 3)
fn ts() -> @builtin(mesh_task_size) vec3u { scratch[0] = vec4f(); payload.b = 1; return vec3u(1); }
@task @payload(other) @workgroup_size(1)
fn ts_other() -> @builtin(mesh_task_size) vec3u { other.a = vec4f(); return vec3u(1); }

struct Vertex { @builtin(position) position: vec4f, @location(0) color: vec4f }
struct Primitive { @builtin(triangle_indices) indices: vec3u, @location(1) @per_primitive tint: vec4f }
struct Numbered { @builtin(triangle_indices) indices: vec3u, @builtin(primitive_index) index: u32 }
struct Out {
    @builtin(vertices) vertices: array<Vertex, 3>, @builtin(primitives) primitives: array<Primitive, 1>,
    @builtin(vertex_count) vertex_count: u32, @builtin(primitive_count) primitive_count: u32,
}
struct OutNumbered {
    @builtin(vertices) vertices: array<Vertex, 3>, @builtin(primitives) primitives: array<Numbered, 1>,
    @builtin(vertex_count) vertex_count: u32, @builtin(primitive_count) primitive_count: u32,
}
var<workgroup> out: Out;
var<workgroup> numbered: OutNumbered;

@mesh(out) @payload(payload) @workgroup_size(1)
fn ms_payload() { out.vertex_count = payload.b; }
@mesh(out) @workgroup_size(1)
fn ms_alone() { out.vertex_count = 3; }
@mesh(numbered) @workgroup_size(4, 4, 1)
fn ms_numbered() { numbered.vertex_count = 3; }

@fragment fn fs(@location(0) c: vec4f, @location(1) @per_primitive t: vec4f) -> @location(0) vec4f { return c + t; }
@fragment fn fs_not_per_primitive(@location(1) t: vec4f) -> @location(0) vec4f { return t; }
@fragment fn fs_too_per_primitive(@location(0) @per_primitive t: vec4f) -> @location(0) vec4f { return t; }
@fragment fn fs_index(@builtin(primitive_index) i: u32) -> @location(0) vec4f { return vec4f(f32(i)); }
