// Pointers that may be out of bounds, to 40 types: each needs a variable to point to instead.
fn take_0(p: ptr<function, i32>) { var q = *p; *p = q; }
fn take_1(p: ptr<function, u32>) { var q = *p; *p = q; }
fn take_2(p: ptr<function, f32>) { var q = *p; *p = q; }
fn take_3(p: ptr<function, vec2<f32>>) { var q = *p; *p = q; }
fn take_4(p: ptr<function, vec3<f32>>) { var q = *p; *p = q; }
fn take_5(p: ptr<function, vec4<f32>>) { var q = *p; *p = q; }
fn take_6(p: ptr<function, vec2<i32>>) { var q = *p; *p = q; }
fn take_7(p: ptr<function, vec3<i32>>) { var q = *p; *p = q; }
fn take_8(p: ptr<function, vec4<i32>>) { var q = *p; *p = q; }
fn take_9(p: ptr<function, mat2x2<f32>>) { var q = *p; *p = q; }
fn take_10(p: ptr<function, mat3x3<f32>>) { var q = *p; *p = q; }
fn take_11(p: ptr<function, mat4x4<f32>>) { var q = *p; *p = q; }
fn take_12(p: ptr<function, mat2x3<f32>>) { var q = *p; *p = q; }
fn take_13(p: ptr<function, mat2x4<f32>>) { var q = *p; *p = q; }
fn take_14(p: ptr<function, mat3x2<f32>>) { var q = *p; *p = q; }
fn take_15(p: ptr<function, mat4x2<f32>>) { var q = *p; *p = q; }
fn take_16(p: ptr<function, vec2<u32>>) { var q = *p; *p = q; }
fn take_17(p: ptr<function, vec3<u32>>) { var q = *p; *p = q; }
fn take_18(p: ptr<function, vec4<u32>>) { var q = *p; *p = q; }
fn take_19(p: ptr<function, array<i32, 3>>) { var q = *p; *p = q; }
fn take_20(p: ptr<function, array<f32, 5>>) { var q = *p; *p = q; }
fn take_21(p: ptr<function, array<vec2<f32>, 2>>) { var q = *p; *p = q; }
fn take_22(p: ptr<function, array<u32, 7>>) { var q = *p; *p = q; }
fn take_23(p: ptr<function, mat4x3<f32>>) { var q = *p; *p = q; }
fn take_24(p: ptr<function, mat3x4<f32>>) { var q = *p; *p = q; }
fn take_25(p: ptr<function, array<array<i32, 2>, 2>>) { var q = *p; *p = q; }
fn take_26(p: ptr<function, array<vec4<f32>, 9>>) { var q = *p; *p = q; }
fn take_27(p: ptr<function, array<i32, 11>>) { var q = *p; *p = q; }
fn take_28(p: ptr<function, array<i32, 12>>) { var q = *p; *p = q; }
fn take_29(p: ptr<function, array<i32, 13>>) { var q = *p; *p = q; }
fn take_30(p: ptr<function, array<i32, 14>>) { var q = *p; *p = q; }
fn take_31(p: ptr<function, array<i32, 15>>) { var q = *p; *p = q; }
fn take_32(p: ptr<function, array<i32, 16>>) { var q = *p; *p = q; }
fn take_33(p: ptr<function, array<i32, 17>>) { var q = *p; *p = q; }
fn take_34(p: ptr<function, array<i32, 18>>) { var q = *p; *p = q; }
fn take_35(p: ptr<function, array<i32, 19>>) { var q = *p; *p = q; }
fn take_36(p: ptr<function, array<i32, 20>>) { var q = *p; *p = q; }
fn take_37(p: ptr<function, array<i32, 21>>) { var q = *p; *p = q; }
fn take_38(p: ptr<function, array<i32, 22>>) { var q = *p; *p = q; }
fn take_39(p: ptr<function, array<i32, 23>>) { var q = *p; *p = q; }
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
    var v_9: array<mat2x2<f32>, 4>;
    var v_10: array<mat3x3<f32>, 4>;
    var v_11: array<mat4x4<f32>, 4>;
    var v_12: array<mat2x3<f32>, 4>;
    var v_13: array<mat2x4<f32>, 4>;
    var v_14: array<mat3x2<f32>, 4>;
    var v_15: array<mat4x2<f32>, 4>;
    var v_16: array<vec2<u32>, 4>;
    var v_17: array<vec3<u32>, 4>;
    var v_18: array<vec4<u32>, 4>;
    var v_19: array<array<i32, 3>, 4>;
    var v_20: array<array<f32, 5>, 4>;
    var v_21: array<array<vec2<f32>, 2>, 4>;
    var v_22: array<array<u32, 7>, 4>;
    var v_23: array<mat4x3<f32>, 4>;
    var v_24: array<mat3x4<f32>, 4>;
    var v_25: array<array<array<i32, 2>, 2>, 4>;
    var v_26: array<array<vec4<f32>, 9>, 4>;
    var v_27: array<array<i32, 11>, 4>;
    var v_28: array<array<i32, 12>, 4>;
    var v_29: array<array<i32, 13>, 4>;
    var v_30: array<array<i32, 14>, 4>;
    var v_31: array<array<i32, 15>, 4>;
    var v_32: array<array<i32, 16>, 4>;
    var v_33: array<array<i32, 17>, 4>;
    var v_34: array<array<i32, 18>, 4>;
    var v_35: array<array<i32, 19>, 4>;
    var v_36: array<array<i32, 20>, 4>;
    var v_37: array<array<i32, 21>, 4>;
    var v_38: array<array<i32, 22>, 4>;
    var v_39: array<array<i32, 23>, 4>;
    take_0(&v_0[n]);
    take_1(&v_1[n]);
    take_2(&v_2[n]);
    take_3(&v_3[n]);
    take_4(&v_4[n]);
    take_5(&v_5[n]);
    take_6(&v_6[n]);
    take_7(&v_7[n]);
    take_8(&v_8[n]);
    take_9(&v_9[n]);
    take_10(&v_10[n]);
    take_11(&v_11[n]);
    take_12(&v_12[n]);
    take_13(&v_13[n]);
    take_14(&v_14[n]);
    take_15(&v_15[n]);
    take_16(&v_16[n]);
    take_17(&v_17[n]);
    take_18(&v_18[n]);
    take_19(&v_19[n]);
    take_20(&v_20[n]);
    take_21(&v_21[n]);
    take_22(&v_22[n]);
    take_23(&v_23[n]);
    take_24(&v_24[n]);
    take_25(&v_25[n]);
    take_26(&v_26[n]);
    take_27(&v_27[n]);
    take_28(&v_28[n]);
    take_29(&v_29[n]);
    take_30(&v_30[n]);
    take_31(&v_31[n]);
    take_32(&v_32[n]);
    take_33(&v_33[n]);
    take_34(&v_34[n]);
    take_35(&v_35[n]);
    take_36(&v_36[n]);
    take_37(&v_37[n]);
    take_38(&v_38[n]);
    take_39(&v_39[n]);
    take_0(&v_0[n + 1]);
}
fn all_1(n: i32) {
    var v_0: array<i32, 4>;
    var v_13: array<mat2x4<f32>, 4>;
    var v_26: array<array<vec4<f32>, 9>, 4>;
    var v_17: array<vec3<u32>, 4>;
    var v_11: array<mat4x4<f32>, 4>;
    var v_24: array<mat3x4<f32>, 4>;
    var v_10: array<mat3x3<f32>, 4>;
    var v_4: array<vec3<f32>, 4>;
    var v_8: array<vec4<i32>, 4>;
    var v_19: array<array<i32, 3>, 4>;
    var v_30: array<array<i32, 14>, 4>;
    var v_14: array<mat3x2<f32>, 4>;
    var v_32: array<array<i32, 16>, 4>;
    var v_27: array<array<i32, 11>, 4>;
    var v_39: array<array<i32, 23>, 4>;
    var v_25: array<array<array<i32, 2>, 2>, 4>;
    var v_6: array<vec2<i32>, 4>;
    var v_23: array<mat4x3<f32>, 4>;
    var v_5: array<vec4<f32>, 4>;
    var v_21: array<array<vec2<f32>, 2>, 4>;
    var v_9: array<mat2x2<f32>, 4>;
    var v_33: array<array<i32, 17>, 4>;
    var v_22: array<array<u32, 7>, 4>;
    var v_36: array<array<i32, 20>, 4>;
    var v_20: array<array<f32, 5>, 4>;
    var v_35: array<array<i32, 19>, 4>;
    var v_3: array<vec2<f32>, 4>;
    var v_16: array<vec2<u32>, 4>;
    var v_37: array<array<i32, 21>, 4>;
    var v_34: array<array<i32, 18>, 4>;
    var v_15: array<mat4x2<f32>, 4>;
    var v_12: array<mat2x3<f32>, 4>;
    var v_2: array<f32, 4>;
    var v_1: array<u32, 4>;
    var v_7: array<vec3<i32>, 4>;
    var v_18: array<vec4<u32>, 4>;
    var v_29: array<array<i32, 13>, 4>;
    var v_31: array<array<i32, 15>, 4>;
    var v_28: array<array<i32, 12>, 4>;
    var v_38: array<array<i32, 22>, 4>;
    take_0(&v_0[n]);
    take_13(&v_13[n]);
    take_26(&v_26[n]);
    take_17(&v_17[n]);
    take_11(&v_11[n]);
    take_24(&v_24[n]);
    take_10(&v_10[n]);
    take_4(&v_4[n]);
    take_8(&v_8[n]);
    take_19(&v_19[n]);
    take_30(&v_30[n]);
    take_14(&v_14[n]);
    take_32(&v_32[n]);
    take_27(&v_27[n]);
    take_39(&v_39[n]);
    take_25(&v_25[n]);
    take_6(&v_6[n]);
    take_23(&v_23[n]);
    take_5(&v_5[n]);
    take_21(&v_21[n]);
    take_9(&v_9[n]);
    take_33(&v_33[n]);
    take_22(&v_22[n]);
    take_36(&v_36[n]);
    take_20(&v_20[n]);
    take_35(&v_35[n]);
    take_3(&v_3[n]);
    take_16(&v_16[n]);
    take_37(&v_37[n]);
    take_34(&v_34[n]);
    take_15(&v_15[n]);
    take_12(&v_12[n]);
    take_2(&v_2[n]);
    take_1(&v_1[n]);
    take_7(&v_7[n]);
    take_18(&v_18[n]);
    take_29(&v_29[n]);
    take_31(&v_31[n]);
    take_28(&v_28[n]);
    take_38(&v_38[n]);
    take_0(&v_0[n + 1]);
}
fn all_2(n: i32) {
    var v_4: array<vec3<f32>, 4>;
    var v_19: array<array<i32, 3>, 4>;
    var v_22: array<array<u32, 7>, 4>;
    var v_38: array<array<i32, 22>, 4>;
    var v_30: array<array<i32, 14>, 4>;
    var v_20: array<array<f32, 5>, 4>;
    var v_11: array<mat4x4<f32>, 4>;
    var v_35: array<array<i32, 19>, 4>;
    var v_32: array<array<i32, 16>, 4>;
    var v_37: array<array<i32, 21>, 4>;
    var v_5: array<vec4<f32>, 4>;
    var v_1: array<u32, 4>;
    var v_8: array<vec4<i32>, 4>;
    var v_0: array<i32, 4>;
    var v_23: array<mat4x3<f32>, 4>;
    var v_33: array<array<i32, 17>, 4>;
    var v_12: array<mat2x3<f32>, 4>;
    var v_26: array<array<vec4<f32>, 9>, 4>;
    var v_17: array<vec3<u32>, 4>;
    var v_13: array<mat2x4<f32>, 4>;
    take_4(&v_4[n]);
    take_19(&v_19[n]);
    take_22(&v_22[n]);
    take_38(&v_38[n]);
    take_30(&v_30[n]);
    take_20(&v_20[n]);
    take_11(&v_11[n]);
    take_35(&v_35[n]);
    take_32(&v_32[n]);
    take_37(&v_37[n]);
    take_5(&v_5[n]);
    take_1(&v_1[n]);
    take_8(&v_8[n]);
    take_0(&v_0[n]);
    take_23(&v_23[n]);
    take_33(&v_33[n]);
    take_12(&v_12[n]);
    take_26(&v_26[n]);
    take_17(&v_17[n]);
    take_13(&v_13[n]);
    take_4(&v_4[n + 1]);
}
@compute @workgroup_size(1)
fn main() {
    all_0(i);
    all_1(i);
    all_2(i);
    var own: array<i32, 4>;
    take_0(&own[i]);
}
