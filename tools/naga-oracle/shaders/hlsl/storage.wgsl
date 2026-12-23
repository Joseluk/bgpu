// Buffers: every way to an address, and values of every shape.
enable f16;
enable wgpu_int64;
struct Small { @size(16) a: f32, b: vec3<f32>, c: u32 }
struct Big { s: Small, m: mat3x2<f32>, n: array<mat2x3<f32>, 2>, h: vec3<f16>, l: vec2<u64>, many: array<Small, 3>, at: atomic<u32>, long: atomic<u64> }
struct Runtime { head: vec4<u32>, tail: array<Big> }
@group(0) @binding(1) var<storage, read_write> run: Runtime;
@group(0) @binding(2) var<storage> indices: array<u32>;
@group(1) @binding(1) var<storage, read_write> one: array<atomic<i32>, 4>;
@group(1) @binding(3) var<storage, read_write> bits: atomic<u32>;
@group(2) @binding(0) var<uniform> small: array<Small, 5>;
@group(2) @binding(1) var<uniform> other: array<vec4<f32>, 5>;
@group(3) @binding(5) var<storage, read_write> plain: mat4x4<f16>;

@compute @workgroup_size(1) fn main() {
    let i = indices[indices[3]];
    run.tail[i].many[indices[i]].b[i] = small[i].b[indices[1]];
    run.tail[indices[i]].m = mat3x2<f32>();
    run.tail[1].n[i] = run.tail[i].n[1];
    run.tail[1].n[i][1] = run.tail[i].n[1][i];
    run.tail[1].n[i][1][i] = other[i][i];
    run.tail[i].many = run.tail[1].many;
    run.tail[i].s = small[2];
    run.tail[i].h = run.tail[i].h.zyx;
    run.tail[i].l.y = run.tail[i].l.x;
    let all = run.tail[2].n;
    _ = all[1];
    _ = atomicLoad(&run.tail[i].at) + atomicMax(&run.tail[i].at, 2u) + atomicLoad(&bits);
    atomicStore(&run.tail[i].at, 1u);
    _ = atomicMin(&run.tail[i].long, 5lu);
    let swapped = atomicCompareExchangeWeak(&one[i], 3, i32(i) + 4);
    if swapped.exchanged { _ = atomicExchange(&one[1], swapped.old_value); }
    _ = atomicSub(&one[2], 1) + atomicAnd(&one[2], 1) + atomicOr(&one[2], 1) + atomicXor(&one[2], 1);
    _ = arrayLength(&run.tail) + arrayLength(&indices);
    plain = plain * plain;
    plain[i][2] = 1.0h;
}
