// Numbers near where Rust starts to write exponents, and beyond what an integer can say.
const small = 0.00001f;
const smaller = -0.000099999f;
const smallest = 1e-45f;
const least_plain = 0.0001f;
const large = 1e16f;
const plain = 9.99e15f;
const largest = 3.40282347e38f;
const minus_zero = -0.0f;
const table = array<array<f32, 2>, 2>(array<f32, 2>(1.5e-5, 0.1), array<f32, 2>(16777216.0, 1.0));
const halves = array<f32, 5>(18.8515625, -18.8515625, 33554450.0, 0.0000152587890625, 1717986944.0);
const least = i32(-2147483648);
const nested = array<vec2<bool>, 2>(vec2<bool>(true, false), vec2<bool>(false));
@group(0) @binding(0) var<storage, read_write> out: array<f32>;
@compute @workgroup_size(1) fn main() {
    var h = halves;
    out[4] = h[u32(out[0])];
    out[0] = small * smaller * smallest * least_plain * large * plain * largest * minus_zero;
    var t = table;
    var n = nested;
    out[1] = t[u32(out[0])][1] + 2.5e-5 + 0.000012345 + 9.5e-5 + 1.2345678e-7 + 1.5e20 + 123456789012345680.0;
    if (least < i32(out[2]) && n[1].x) { out[3] = f32(4294967295u) + f32(-7); }
}
