// Subgroup operations of each kind.
@group(0) @binding(0) var<storage, read_write> out: array<vec4<f32>>;
@compute @workgroup_size(8)
fn main(@builtin(subgroup_invocation_id) i: u32, @builtin(num_subgroups) n: u32, @builtin(subgroup_id) id: u32) {
    let v = out[i];
    var r = subgroupAdd(v) + subgroupMul(v) + subgroupMin(v) + subgroupMax(v) + subgroupExclusiveAdd(v) + subgroupExclusiveMul(v) + subgroupInclusiveAdd(v) + subgroupInclusiveMul(v);
    let b = subgroupBallot(v.x > 0.0);
    r.x += f32(subgroupAnd(i) + subgroupOr(n) + subgroupXor(id) + b.y);
    if subgroupAll(v.y > 1.0) || subgroupAny(v.z < 1.0) { r += subgroupBroadcastFirst(v) + subgroupBroadcast(v, 3u); }
    r += subgroupShuffle(v, i) + subgroupShuffleDown(v, 1u) + subgroupShuffleUp(v, 2u) + subgroupShuffleXor(v, n);
    r += quadBroadcast(v, 2u) + quadSwapX(v) + quadSwapY(v) + quadSwapDiagonal(v);
    out[i] = r;
}
