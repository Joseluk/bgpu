// Workgroup memory of every shape.
struct Inner { m: mat3x2<f32>, a: array<mat2x2<f32>, 3>, v: vec3<i32>, at: atomic<u32> }
struct Outer { inner: array<Inner, 2>, grid: array<array<array<f32, 1>, 5>, 4>, flag: bool }
var<workgroup> scalar: u32;
var<workgroup> outer: Outer;
var<workgroup> many: array<array<vec4<f32>, 7>, 1>;
var<workgroup> matrices: array<mat4x2<f32>, 9>;
var<workgroup> unused: array<u32, 100>;
var<workgroup> count: atomic<i32>;

fn touch(i: u32) -> f32 { return many[0][i].x + matrices[i][1].y; }

@compute @workgroup_size(4, 3, 2) fn main(@builtin(local_invocation_index) i: u32) {
    scalar = i;
    outer.inner[i].m[1] = outer.inner[0].a[2][i];
    outer.flag = touch(i) > 0.0;
    atomicStore(&outer.inner[1].at, 3u);
    let old = atomicCompareExchangeWeak(&count, 1, 2);
    if old.exchanged { atomicSub(&count, old.old_value); }
    _ = workgroupUniformLoad(&scalar);
    let grid = workgroupUniformLoad(&outer.grid);
    _ = grid[1];
}
@compute @workgroup_size(1) fn other(@builtin(workgroup_id) id: vec3<u32>) { scalar = id.x; }
@compute @workgroup_size(2) fn none() {}
