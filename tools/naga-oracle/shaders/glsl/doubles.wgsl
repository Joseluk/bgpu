enable wgpu_f64;
const a = 0.00001lf;
const b = 1e16lf;
const c = array<f64, 3>(0.1lf, 1.7976931348623157e308lf, 0.000012345678901234lf);
var<private> v: vec3<f64>;
var<private> m: mat3x2<f64> = mat3x2<f64>(1lf, 2lf, 3lf, 4lf, 5lf, 6lf);
fn f(x: f64) -> vec2<f64> { return vec2<f64>(x) * m[1] + select(vec2<f64>(a), vec2<f64>(b), vec2<f64>(x) < m[0]); }
@compute @workgroup_size(1) fn main() {
    v = vec3<f64>(f(c[0]), f64(1u)) % 2lf;
    v.x = f64(i32(v.y)) + dot(v, v);
}
