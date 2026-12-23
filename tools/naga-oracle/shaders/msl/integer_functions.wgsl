// Every function and operator of integers.
enable wgpu_int64;
enable wgpu_int16;
fn of_i32(a: i32, b: i32, c: i32) -> i32 {
    var r = a + b * c - b;
    r = (r / b) % c;
    r = (r & a) | (b ^ ~c);
    r = (r << u32(3u)) >> u32(1u);
    r += min(a, b) + max(b, c) + clamp(a, b, c) + abs(a);
    r = -r + sign(b);
    r += extractBits(a, 3u, 5u) + insertBits(a, b, 2u, 7u) + countOneBits(a) + reverseBits(b);
    r += countLeadingZeros(a) + countTrailingZeros(b) + firstLeadingBit(c) + firstTrailingBit(a);
    r += b;
    r -= c;
    r *= a;
    return r;
}
fn of_u32(a: u32, b: u32, c: u32) -> u32 {
    var r = a + b * c - b;
    r = (r / b) % c;
    r = (r & a) | (b ^ ~c);
    r = (r << u32(3u)) >> u32(1u);
    r += min(a, b) + max(b, c) + clamp(a, b, c) + abs(a);
    r += extractBits(a, 3u, 5u) + insertBits(a, b, 2u, 7u) + countOneBits(a) + reverseBits(b);
    r += countLeadingZeros(a) + countTrailingZeros(b) + firstLeadingBit(c) + firstTrailingBit(a);
    r += b;
    r -= c;
    r *= a;
    return r;
}
fn of_vec2_i32(a: vec2<i32>, b: vec2<i32>, c: vec2<i32>) -> vec2<i32> {
    var r = a + b * c - b;
    r = (r / b) % c;
    r = (r & a) | (b ^ ~c);
    r = (r << vec2<u32>(3u)) >> vec2<u32>(1u);
    r += min(a, b) + max(b, c) + clamp(a, b, c) + abs(a);
    r = -r + sign(b);
    r += vec2<i32>(dot(a, b));
    r += extractBits(a, 3u, 5u) + insertBits(a, b, 2u, 7u) + countOneBits(a) + reverseBits(b);
    r += countLeadingZeros(a) + countTrailingZeros(b) + firstLeadingBit(c) + firstTrailingBit(a);
    r += b;
    r -= c;
    r *= a;
    return r;
}
fn of_vec3_u32(a: vec3<u32>, b: vec3<u32>, c: vec3<u32>) -> vec3<u32> {
    var r = a + b * c - b;
    r = (r / b) % c;
    r = (r & a) | (b ^ ~c);
    r = (r << vec3<u32>(3u)) >> vec3<u32>(1u);
    r += min(a, b) + max(b, c) + clamp(a, b, c) + abs(a);
    r += vec3<u32>(dot(a, b));
    r += extractBits(a, 3u, 5u) + insertBits(a, b, 2u, 7u) + countOneBits(a) + reverseBits(b);
    r += countLeadingZeros(a) + countTrailingZeros(b) + firstLeadingBit(c) + firstTrailingBit(a);
    r += b;
    r -= c;
    r *= a;
    return r;
}
fn of_vec4_i32(a: vec4<i32>, b: vec4<i32>, c: vec4<i32>) -> vec4<i32> {
    var r = a + b * c - b;
    r = (r / b) % c;
    r = (r & a) | (b ^ ~c);
    r = (r << vec4<u32>(3u)) >> vec4<u32>(1u);
    r += min(a, b) + max(b, c) + clamp(a, b, c) + abs(a);
    r = -r + sign(b);
    r += vec4<i32>(dot(a, b));
    r += extractBits(a, 3u, 5u) + insertBits(a, b, 2u, 7u) + countOneBits(a) + reverseBits(b);
    r += countLeadingZeros(a) + countTrailingZeros(b) + firstLeadingBit(c) + firstTrailingBit(a);
    r += b;
    r -= c;
    r *= a;
    return r;
}
fn of_i64(a: i64, b: i64, c: i64) -> i64 {
    var r = a + b * c - b;
    r = (r / b) % c;
    r = (r & a) | (b ^ ~c);
    r = (r << u32(3u)) >> u32(1u);
    r += min(a, b) + max(b, c) + clamp(a, b, c) + abs(a);
    r = -r + sign(b);
    r += b;
    r -= c;
    r *= a;
    return r;
}
fn of_u64(a: u64, b: u64, c: u64) -> u64 {
    var r = a + b * c - b;
    r = (r / b) % c;
    r = (r & a) | (b ^ ~c);
    r = (r << u32(3u)) >> u32(1u);
    r += min(a, b) + max(b, c) + clamp(a, b, c) + abs(a);
    r += b;
    r -= c;
    r *= a;
    return r;
}
fn of_vec2_i64(a: vec2<i64>, b: vec2<i64>, c: vec2<i64>) -> vec2<i64> {
    var r = a + b * c - b;
    r = (r / b) % c;
    r = (r & a) | (b ^ ~c);
    r = (r << vec2<u32>(3u)) >> vec2<u32>(1u);
    r += min(a, b) + max(b, c) + clamp(a, b, c) + abs(a);
    r = -r + sign(b);
    r += vec2<i64>(dot(a, b));
    r += b;
    r -= c;
    r *= a;
    return r;
}
fn of_vec3_u64(a: vec3<u64>, b: vec3<u64>, c: vec3<u64>) -> vec3<u64> {
    var r = a + b * c - b;
    r = (r / b) % c;
    r = (r & a) | (b ^ ~c);
    r = (r << vec3<u32>(3u)) >> vec3<u32>(1u);
    r += min(a, b) + max(b, c) + clamp(a, b, c) + abs(a);
    r += vec3<u64>(dot(a, b));
    r += b;
    r -= c;
    r *= a;
    return r;
}
fn of_i16(a: i16, b: i16, c: i16) -> i16 {
    var r = a + b * c - b;
    r = (r / b) % c;
    r = (r & a) | (b ^ ~c);
    r = (r << u32(3u)) >> u32(1u);
    r += min(a, b) + max(b, c) + clamp(a, b, c) + abs(a);
    r = -r + sign(b);
    r += b;
    r -= c;
    r *= a;
    return r;
}
fn of_u16(a: u16, b: u16, c: u16) -> u16 {
    var r = a + b * c - b;
    r = (r / b) % c;
    r = (r & a) | (b ^ ~c);
    r = (r << u32(3u)) >> u32(1u);
    r += min(a, b) + max(b, c) + clamp(a, b, c) + abs(a);
    r += b;
    r -= c;
    r *= a;
    return r;
}
fn of_vec3_i16(a: vec3<i16>, b: vec3<i16>, c: vec3<i16>) -> vec3<i16> {
    var r = a + b * c - b;
    r = (r / b) % c;
    r = (r & a) | (b ^ ~c);
    r = (r << vec3<u32>(3u)) >> vec3<u32>(1u);
    r += min(a, b) + max(b, c) + clamp(a, b, c) + abs(a);
    r = -r + sign(b);
    r += vec3<i16>(dot(a, b));
    r += b;
    r -= c;
    r *= a;
    return r;
}
fn of_vec2_u16(a: vec2<u16>, b: vec2<u16>, c: vec2<u16>) -> vec2<u16> {
    var r = a + b * c - b;
    r = (r / b) % c;
    r = (r & a) | (b ^ ~c);
    r = (r << vec2<u32>(3u)) >> vec2<u32>(1u);
    r += min(a, b) + max(b, c) + clamp(a, b, c) + abs(a);
    r += vec2<u16>(dot(a, b));
    r += b;
    r -= c;
    r *= a;
    return r;
}
@group(0) @binding(0) var<storage, read_write> out: array<vec4<i32>>;
@compute @workgroup_size(1)
fn main() {
    let v = out[0];
    let u = vec4<u32>(v);
    out[1] = of_vec4_i32(v, out[2], out[3]);
    out[2] = vec4<i32>(of_vec2_i32(v.xy, v.yz, v.zw), of_i32(v.x, v.y, v.z), i32(of_u32(u.x, u.y, u.z)));
    out[3] = vec4<i32>(vec3<i32>(of_vec3_u32(u.xyz, u.yzw, u.xyw)), i32(of_i64(i64(v.x), -9223372036854775807li - 1li, 5li)));
    out[4] = vec4<i32>(i32(of_u64(u64(u.x), 18446744073709551615lu, 3lu)), -2147483648, i32(of_vec2_i64(vec2<i64>(v.xy), vec2<i64>(v.zw), vec2<i64>(v.xz)).y), i32(of_vec3_u64(vec3<u64>(u.xyz), vec3<u64>(u.yzw), vec3<u64>(u.zwx)).z));
}
