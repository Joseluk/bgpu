struct Inner { value: f32, more: vec3<f32>, m: mat2x3<f32>, end: u32 }
struct Data { a: u32, inner: Inner, b: vec2<i32>, last: i32 }
var<immediate> data: Data;
var<immediate> other: vec4<f32>;
@fragment fn one() -> @location(0) vec4f { return vec4f(data.inner.m[1], data.inner.value); }
@vertex fn two() -> @builtin(position) vec4f { return other; }
@compute @workgroup_size(1) fn three() { var x = data.inner; }
