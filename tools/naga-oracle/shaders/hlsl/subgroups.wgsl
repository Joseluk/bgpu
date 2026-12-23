@group(0) @binding(0) var<storage, read_write> out: array<vec4<u32>>;
@compute @workgroup_size(4) fn members(@builtin(num_subgroups) n: u32, @builtin(subgroup_id) id: u32, @builtin(subgroup_size) size: u32, @builtin(subgroup_invocation_id) i: u32) {
    let b = subgroupBallot(i % 2u == 0u);
    out[0] = b + subgroupBallot(true);
    out[1] = vec4(subgroupInclusiveAdd(i), subgroupExclusiveAdd(size), subgroupInclusiveMul(i + 1u), subgroupExclusiveMul(n));
    out[2] = vec4(subgroupMin(i), subgroupMax(i), subgroupAdd(id), subgroupMul(i));
    out[3] = vec4(subgroupAnd(i), subgroupOr(i), subgroupXor(i), u32(subgroupAny(i > 1u) || subgroupAll(i > 2u)));
    out[4] = vec4(subgroupBroadcastFirst(i), subgroupBroadcast(i, 1u), subgroupShuffle(i, size - 1u), subgroupShuffleUp(i, 1u));
    out[5] = vec4(subgroupShuffleDown(i, 1u), subgroupShuffleXor(i, 1u), quadBroadcast(i, 2u), quadSwapX(i));
    out[6] = vec4(quadSwapY(i), quadSwapDiagonal(i), 0u, 0u);
    subgroupBarrier();
    workgroupBarrier();
    storageBarrier();
    textureBarrier();
}
@compute @workgroup_size(4) fn arguments(@builtin(num_subgroups) n: u32, @builtin(subgroup_id) id: u32, @builtin(num_workgroups) w: vec3<u32>) {
    out[n] = vec4(w, id);
}
@compute @workgroup_size(4) fn indexed(@builtin(subgroup_id) id: u32, @builtin(local_invocation_index) i: u32) { out[i] = vec4(id); }
@fragment fn pixels(@builtin(subgroup_size) size: u32) -> @location(0) vec4<u32> { return vec4(size); }
