// Variables in every address space, names that need care, and pointers.
struct Vec2 { x: f32, float: vec3f, input: array<mat2x2f, 3> }
struct Tail { head: Vec2, count: atomic<u32>, tail: array<Vec2> }
struct Pair { a: atomic<i32>, b: array<atomic<u32>, 2>, c: array<array<vec2f, 2>, 3>, d: bool }
@group(0) @binding(0) var<uniform> uniform_: Vec2;
@group(0) @binding(1) var<storage, read_write> tail: Tail;
@group(0) @binding(2) var<storage> list: array<vec4u>;
@group(2) @binding(1) var<storage> fixed: array<array<u32, 4>, 5>;
@group(3) @binding(7) var<uniform> scalar: u32;
@group(3) @binding(8) var<storage, read_write> signed: atomic<i32>;
@group(3) @binding(9) var<storage> unused: array<u32>;
var<private> a: array<array<i32, 2>, 3>;
var<private> b = Plain(vec3f(1.0), true, array<u32, 2>(1u, 2u));
var<private> c: mat3x4f;
struct Plain { a: vec3f, b: bool, c: array<u32, 2> }
var<workgroup> pair: Pair;
var<workgroup> number: u32;
var<workgroup> big: array<Plain, 4>;
var<workgroup> gate: atomic<u32>;
const gl_x = 3;
fn change(p: ptr<function, array<u32, 3>>, q: ptr<private, Plain>, r: ptr<function, f32>, sampler_: array<u32, 3>) -> array<u32, 3> {
    (*p)[1] += sampler_[gl_x - 1];
    (*q).a.y = *r;
    *r += 1.0;
    return *p;
}
fn uses_nothing(x: f32) -> f32 { return x * 2.0; }
fn uses_unused() -> u32 { return unused[1] + arrayLength(&unused); }
fn kills() { discard; }
@compute @workgroup_size(1) fn main(@builtin(local_invocation_index) i: u32) {
    var local = array<u32, 3>(1u, i, 3u);
    var f = uniform_.x + uniform_.float.y + uniform_.input[i][1].x + tail.tail[i].input[1][i][0] + c[i].z;
    var m: mat2x3f;
    let got = change(&local, &b, &f, local);
    tail.head.x = f + m[1][i];
    tail.tail[2] = tail.head;
    a[i][1] = i32(got[i] + arrayLength(&tail.tail) + arrayLength(&list) + list[1].y + fixed[1][i] + scalar);
    number = u32(a[2][i]);
    pair.c[i][1].y = f;
    pair.d = !pair.d;
    big[i] = b;
    let loaded = workgroupUniformLoad(&number) + workgroupUniformLoad(&big)[1].c[i] + workgroupUniformLoad(&gate);
    atomicStore(&pair.a, i32(loaded));
    atomicStore(&pair.b[i], atomicLoad(&tail.count));
    let x = atomicAdd(&pair.a, 1) + atomicSub(&pair.a, -2) + atomicLoad(&signed) + atomicMax(&signed, 1) + atomicMin(&signed, 2) + atomicExchange(&signed, 3);
    let y = atomicAnd(&tail.count, 1u) + atomicOr(&tail.count, 2u) + atomicXor(&tail.count, 3u);
    let z = atomicCompareExchangeWeak(&signed, x + 1, 2);
    if (z.exchanged) {
        let again = atomicCompareExchangeWeak(&tail.count, y + 1u, u32(z.old_value));
        atomicSub(&tail.count, again.old_value);
    }
    storageBarrier();
    workgroupBarrier();
    textureBarrier();
}
@fragment fn other() { kills(); }
@compute @workgroup_size(1) fn odd(@builtin(local_invocation_index) i: u32) { number = u32(uses_nothing(f32(i))) + uses_unused(); }
