// Immediates of every type that can be one, some at odd offsets.
enable f16;
enable wgpu_int64;
enable wgpu_f64;

struct Inner { a: vec3<f32>, b: f16, c: f16, d: mat3x2<f32> }
struct Data {
    h: f16, k: f16, f: f32, n: i32, w: u32, d: f64, l: i64, m: u64,
    h2: vec2<f16>, h3: vec3<f16>, d2: vec2<f64>, l3: vec3<i64>, u2: vec2<u32>,
    m22: mat2x2<f32>, m43: mat4x3<f32>, mh: mat2x4<f16>, inner: Inner, last: f32,
}
var<immediate> data: Data;

fn read(i: u32) -> f32 { return data.m43[i][1] + data.inner.a[i] + data.inner.d[1].x; }

@compute @workgroup_size(1)
fn whole() {
    let all = data;
    _ = all.m22;
    var copy = data;
    copy.inner.d[2] = data.inner.d[0];
    _ = read(u32(data.h2.y));
}

@fragment
fn part(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return vec4(data.last, read(1u), vec2<f32>(data.h3.xy)); }

@vertex
fn unused() -> @builtin(position) vec4<f32> { return vec4<f32>(); }
