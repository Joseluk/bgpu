// The ends of each type, and numbers that need an exponent.
enable f16;
enable wgpu_int16;
enable wgpu_int64;
enable wgpu_f64;
const least = -2147483648;
const longest = i64(-9223372036854775807 - 1);
const small = 1e-7f;
const table = array<vec2<f32>, 3>(vec2(1e20), vec2(0.0001, 0.00001), vec2(16777216.0, 1e16));
const nested = array<array<i32, 2>, 2>(array(1, -1), array(0x7fffffff, 0));
struct Pair { a: f32, b: array<u32, 2> }
const pair = Pair(3.4028235e38, array(4294967295u, 0u));
var<private> held: Pair = pair;
var<private> zero: array<Pair, 2>;
@compute @workgroup_size(1) fn main() {
    var a = least; var b = longest; var c = small; var d = 18446744073709551615lu; var e = 9223372036854775807li;
    var f = 1e300lf; var g = 4.9406564584124654e-324lf; var h = 6.1e-5h; var i = 65504.0h; var j = i16(-32768); var k = u16(65535);
    var l = 1.17549435e-38f; var m = 123456789.0f; var n = 0.1f; var o = -0.0f; var p = vec3<bool>(true, false, true);
    var q = table; var r = nested; var s = 123456789012345680.0lf; var t = 1e15f; var u = 999999999999999900.0lf;
    held.b[1] += u32(r[1][0]);
    zero[held.b[0]] = held;
    q[held.b[0]].x = 1.0;
    _ = array<f32, 2>(); _ = Pair();
}
