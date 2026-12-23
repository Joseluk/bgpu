// Pointers that may be out of bounds, to 9 types: each needs a variable to point to instead.
fn take_0(p: ptr<function, i32>) { var q = *p; *p = q; }
fn take_1(p: ptr<function, u32>) { var q = *p; *p = q; }
fn take_2(p: ptr<function, f32>) { var q = *p; *p = q; }
fn take_3(p: ptr<function, vec2<f32>>) { var q = *p; *p = q; }
fn take_4(p: ptr<function, vec3<f32>>) { var q = *p; *p = q; }
fn take_5(p: ptr<function, vec4<f32>>) { var q = *p; *p = q; }
fn take_6(p: ptr<function, vec2<i32>>) { var q = *p; *p = q; }
fn take_7(p: ptr<function, vec3<i32>>) { var q = *p; *p = q; }
fn take_8(p: ptr<function, vec4<i32>>) { var q = *p; *p = q; }
@group(0) @binding(0) var<storage, read_write> i: i32;
fn all_0(n: i32) {
    var v_0: array<i32, 4>;
    var v_1: array<u32, 4>;
    var v_2: array<f32, 4>;
    var v_3: array<vec2<f32>, 4>;
    var v_4: array<vec3<f32>, 4>;
    var v_5: array<vec4<f32>, 4>;
    var v_6: array<vec2<i32>, 4>;
    var v_7: array<vec3<i32>, 4>;
    var v_8: array<vec4<i32>, 4>;
    take_0(&v_0[n]);
    take_1(&v_1[n]);
    take_2(&v_2[n]);
    take_3(&v_3[n]);
    take_4(&v_4[n]);
    take_5(&v_5[n]);
    take_6(&v_6[n]);
    take_7(&v_7[n]);
    take_8(&v_8[n]);
    take_0(&v_0[n + 1]);
}
fn all_1(n: i32) {
    var v_7: array<vec3<i32>, 4>;
    var v_3: array<vec2<f32>, 4>;
    var v_5: array<vec4<f32>, 4>;
    var v_0: array<i32, 4>;
    var v_1: array<u32, 4>;
    var v_6: array<vec2<i32>, 4>;
    var v_4: array<vec3<f32>, 4>;
    var v_2: array<f32, 4>;
    var v_8: array<vec4<i32>, 4>;
    take_7(&v_7[n]);
    take_3(&v_3[n]);
    take_5(&v_5[n]);
    take_0(&v_0[n]);
    take_1(&v_1[n]);
    take_6(&v_6[n]);
    take_4(&v_4[n]);
    take_2(&v_2[n]);
    take_8(&v_8[n]);
    take_7(&v_7[n + 1]);
}
fn all_2(n: i32) {
    var v_6: array<vec2<i32>, 4>;
    var v_1: array<u32, 4>;
    var v_4: array<vec3<f32>, 4>;
    var v_7: array<vec3<i32>, 4>;
    take_6(&v_6[n]);
    take_1(&v_1[n]);
    take_4(&v_4[n]);
    take_7(&v_7[n]);
    take_6(&v_6[n + 1]);
}
@compute @workgroup_size(1)
fn main() {
    all_0(i);
    all_1(i);
    all_2(i);
    var own: array<i32, 4>;
    take_0(&own[i]);
}
