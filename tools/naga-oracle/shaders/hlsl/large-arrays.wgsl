var<workgroup> big: array<array<array<atomic<u32>, 20000>, 20000>, 1>;
var<workgroup> bigger: array<array<u32, 65536>, 8191>;
@compute @workgroup_size(1) fn main() { atomicStore(&big[0][0][0], 1u); }
@compute @workgroup_size(1) fn second() { bigger[0][0] = 1u; }
