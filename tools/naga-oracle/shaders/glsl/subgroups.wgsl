@group(0) @binding(0) var<storage, read_write> out: vec4u;
@compute @workgroup_size(1) fn main() {
    let b = out.x > 1u;
    let v = out.xyz;
    var r = subgroupBallot(b);
    r.x += u32(subgroupAll(b)) + u32(subgroupAny(b)) + subgroupAdd(out.x) + subgroupMul(out.x) + subgroupMin(out.x) + subgroupMax(out.x) + subgroupAnd(out.x) + subgroupOr(out.x) + subgroupXor(out.x);
    r += vec4u(subgroupExclusiveAdd(v) + subgroupExclusiveMul(v) + subgroupInclusiveAdd(v) + subgroupInclusiveMul(v), 1u);
    r += subgroupBroadcastFirst(out) + subgroupBroadcast(out, 4u) + subgroupShuffle(out, r.x) + subgroupShuffleDown(out, 1u) + subgroupShuffleUp(out, 1u) + subgroupShuffleXor(out, 3u);
    r += quadBroadcast(out, 2u) + quadSwapX(out) + quadSwapY(out) + quadSwapDiagonal(out);
    subgroupBarrier();
    out = r;
}
