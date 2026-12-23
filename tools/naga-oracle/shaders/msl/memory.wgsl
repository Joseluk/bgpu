// Workgroup memory to clear, and structs with gaps.
struct Inner { a: atomic<u32>, b: array<atomic<i32>, 3>, c: vec3<f32> }
struct Outer { x: Inner, y: array<Inner, 2>, z: f32 }
struct Gaps { @align(16) a: f32, @size(32) b: vec3<f32>, c: vec3<f32>, d: f32, e: vec3<f32>, @align(32) f: mat3x3<f32>, g: vec3<u32> }
struct Runtime { n: u32, m: vec3<f32>, list: array<Gaps> }
var<workgroup> outer: Outer;
var<workgroup> plain: array<vec3<f32>, 8>;
var<workgroup> flag: bool;
@group(0) @binding(0) var<storage, read_write> runtime: Runtime;
@group(0) @binding(1) var<storage, read> matrices: array<mat4x3<f32>>;
@group(1) @binding(0) var<uniform> gaps: array<Gaps, 3>;
fn gap(i: u32) -> Gaps { return Gaps(1.0, vec3<f32>(f32(i)), gaps[i].c, 4.0, gaps[i].e * gaps[1].f, mat3x3<f32>(), gaps[2].g + 1u); }
@compute @workgroup_size(8, 2)
fn main(@builtin(workgroup_id) w: vec3<u32>, @builtin(num_workgroups) n: vec3<u32>, @builtin(local_invocation_id) l: vec3<u32>) {
    let v = workgroupUniformLoad(&flag);
    plain[l.x] = gaps[w.x].b.zyx + matrices[n.x][l.y];
    outer.y[l.x].c[w.y] = plain[l.z][l.y];
    runtime.list[l.x].b = vec3<f32>(f32(atomicLoad(&outer.x.a)), vec2<f32>());
    runtime.list[l.x] = gap(arrayLength(&runtime.list));
    runtime.list[2].e.y = matrices[arrayLength(&matrices) - 1u][3].z;
    atomicStore(&outer.y[1].b[l.y], atomicSub(&outer.x.b[2], 4) + atomicXor(&outer.x.b[l.x], 1) + atomicExchange(&outer.x.b[0], 9));
    atomicMax(&outer.x.a, 3u); atomicMin(&outer.x.a, 3u); atomicAnd(&outer.x.a, 3u); atomicOr(&outer.x.a, 3u);
    storageBarrier(); workgroupBarrier(); textureBarrier();
    _ = v;
}
