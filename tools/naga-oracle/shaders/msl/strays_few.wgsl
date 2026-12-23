// Pointers that may be out of bounds, to 3 types: each needs a variable to point to instead.
fn take_0(p: ptr<function, i32>) { var q = *p; *p = q; }
fn take_1(p: ptr<function, u32>) { var q = *p; *p = q; }
fn take_2(p: ptr<function, f32>) { var q = *p; *p = q; }
@group(0) @binding(0) var<storage, read_write> i: i32;
fn all_0(n: i32) {
    var v_0: array<i32, 4>;
    var v_1: array<u32, 4>;
    var v_2: array<f32, 4>;
    take_0(&v_0[n]);
    take_1(&v_1[n]);
    take_2(&v_2[n]);
    take_0(&v_0[n + 1]);
}
fn all_1(n: i32) {
    var v_2: array<f32, 4>;
    var v_1: array<u32, 4>;
    var v_0: array<i32, 4>;
    take_2(&v_2[n]);
    take_1(&v_1[n]);
    take_0(&v_0[n]);
    take_2(&v_2[n + 1]);
}
fn all_2(n: i32) {
    var v_2: array<f32, 4>;
    var v_0: array<i32, 4>;
    take_2(&v_2[n]);
    take_0(&v_0[n]);
    take_2(&v_2[n + 1]);
}
@compute @workgroup_size(1)
fn main() {
    all_0(i);
    all_1(i);
    all_2(i);
    var own: array<i32, 4>;
    take_0(&own[i]);
}
