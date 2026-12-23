// Functions that versions of GLSL lack or define differently, on every shape.
@group(0) @binding(0) var<storage, read_write> out: array<vec4u>;
struct Inputs { i: i32, u: u32, f: f32, i2: vec2i, u2: vec2u, f2: vec2f, i3: vec3i, u3: vec3u, f3: vec3f, i4: vec4i, u4: vec4u, f4: vec4f }
@group(0) @binding(1) var<uniform> in: Inputs;

fn zeros() -> vec4u {
    var r = countTrailingZeros(in.u4) + bitcast<vec4u>(countTrailingZeros(in.i4)) + countLeadingZeros(in.u4) + bitcast<vec4u>(countLeadingZeros(in.i4));
    r += vec4u(countTrailingZeros(in.u3) + bitcast<vec3u>(countTrailingZeros(in.i3)) + countLeadingZeros(in.u3) + bitcast<vec3u>(countLeadingZeros(in.i3)), 1u);
    r += vec4u(countTrailingZeros(in.u2) + bitcast<vec2u>(countTrailingZeros(in.i2)), countLeadingZeros(in.u2) + bitcast<vec2u>(countLeadingZeros(in.i2)));
    r.x += countTrailingZeros(in.u) + u32(countTrailingZeros(in.i)) + countLeadingZeros(in.u) + u32(countLeadingZeros(in.i));
    return r;
}
fn bits() -> vec4u {
    var r = countOneBits(in.u4) + reverseBits(in.u4) + firstLeadingBit(in.u4) + firstTrailingBit(in.u4) + abs(in.u4);
    r += vec4u(countOneBits(in.i4) + reverseBits(in.i4) + firstLeadingBit(in.i4) + firstTrailingBit(in.i4) + abs(in.i4) + sign(in.i4));
    r += vec4u(abs(in.u3) + firstLeadingBit(in.u3), abs(in.u) + firstTrailingBit(in.u) + countOneBits(in.u));
    r += vec4u(abs(in.u2), firstTrailingBit(in.u2));
    r += extractBits(in.u4, in.u, in.u + 1u) + vec4u(extractBits(in.i4, 3u, in.u));
    r += insertBits(in.u4, r, in.u * 2u, 5u) + vec4u(insertBits(in.i4, in.i4, in.u, in.u));
    r.x += extractBits(in.u, 1u, 2u) + u32(insertBits(in.i, 7, in.u, 3u));
    return r;
}
fn integers() -> vec4u {
    var r = clamp(in.u4, vec4u(1u), vec4u(9u)) + vec4u(clamp(in.i4, vec4i(-1), vec4i(9))) + min(in.u4, max(in.u4, vec4u(2u)));
    r.x += clamp(in.u, 1u, 3u) + u32(clamp(in.i, -4, 3)) + dot(in.u4, in.u4) + u32(dot(in.i3, in.i3)) + dot(in.u2, in.u2 + 1u);
    r.y += u32(dot4I8Packed(in.u, in.u + 1u)) + dot4U8Packed(in.u, 3u);
    r += in.u4 % 7u + 7u % in.u4 + in.u4 % in.u4 + vec4u(in.i4 % (in.i4 + 1)) + in.u % 5u;
    return r;
}
fn packing() -> vec4u {
    var r = vec4u(pack4x8snorm(in.f4), pack4x8unorm(in.f4), pack2x16snorm(in.f2), pack2x16unorm(in.f2));
    r += vec4u(pack2x16float(in.f2), pack4xI8(in.i4), pack4xU8(in.u4), pack4xI8Clamp(in.i4 + 1)) + pack4xU8Clamp(in.u4);
    return r;
}
fn unpacking() -> vec4f {
    var r = unpack4x8snorm(in.u + 1u) + unpack4x8unorm(in.u * 3u) + vec4f(unpack4xI8(in.u + 2u)) + vec4f(unpack4xU8(in.u));
    r += vec4f(unpack2x16snorm(in.u), unpack2x16unorm(in.u)) + vec4f(unpack2x16float(in.u), 0.0, 1.0);
    return r;
}
fn floats() -> vec4f {
    var r = saturate(in.f4) + vec4f(saturate(in.f3), saturate(in.f)) + vec4f(saturate(in.f2), clamp(in.f2, vec2f(0.0), in.f2));
    r += quantizeToF16(in.f4) + vec4f(quantizeToF16(in.f3), quantizeToF16(in.f)) + vec4f(quantizeToF16(in.f2 + 1.0), fma(in.f2, in.f2, in.f2));
    r += in.f4 % 3.0 + 3.0 % in.f4 + in.f4 % in.f4 + in.f % 2.0 + dot(in.f4, in.f4);
    let m = modf(in.f4);
    let e = frexp(in.f3);
    r += m.fract + m.whole + vec4f(e.fract, f32(e.exp.x)) + modf(in.f).whole + frexp(in.f).fract + ldexp(in.f, 3);
    r += atan2(in.f4, r) + mix(r, in.f4, 0.5) + mix(r, in.f4, in.f4) + round(r) + inverseSqrt(r) + smoothstep(r, r, r) + step(r, r) + radians(r) + degrees(r);
    r += vec4f(cross(in.f3, in.f3), distance(in.f3, in.f3)) + faceForward(r, r, r) + reflect(r, r) + refract(r, r, 0.5) + normalize(r) * length(r);
    r += sinh(r) + cosh(r) + tanh(r) + asinh(r) + acosh(r) + atanh(r) + exp2(r) + log2(r) + pow(r, r) + fract(r) + trunc(r) + ceil(r) + floor(r) + sign(r);
    let t = transpose(mat2x3f(in.f3, in.f3));
    return r * determinant(mat3x3f(in.f3, in.f3, in.f3)) + vec4f(t[0], t[1]);
}
fn choices() -> vec4u {
    let c4 = in.f4 < vec4f(1.0);
    let c3 = in.i3 >= vec3i(1);
    let c2 = in.u2 != vec2u(1u);
    let b = select(c4, !c4, c4 & (in.u4 == in.u4)) | (in.i4 > in.i4) | (in.i4 <= in.i4);
    var r = select(in.u4, in.u4 + 1u, b) + vec4u(select(in.i4, in.i4 + 1, c4)) + vec4u(select(in.f4, in.f4 + 1.0, c4));
    r += vec4u(select(in.u3, in.u3 + 1u, c3), select(1u, 2u, all(c3) || any(c2))) + vec4u(select(in.u2, in.u2, c2), vec2u(select(in.i2, in.i2, in.u > 3u)));
    let x = in.u > 1u;
    let y = in.i > 1;
    r.x += u32((x & y) | (y | x)) + u32(x && y || !x) + u32(x != y) + ~in.u + (in.u ^ 1u) + (in.u << 3u) + (in.u >> 2u) + u32(-in.i);
    return r;
}
@compute @workgroup_size(2, 3) fn main() {
    out[0] = zeros() + bits() + integers();
    out[1] = packing() + vec4u(unpacking()) + vec4u(floats()) + choices();
}
