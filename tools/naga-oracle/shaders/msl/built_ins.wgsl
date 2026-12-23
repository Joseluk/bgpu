// The rest of what the pipeline supplies.
@compute @workgroup_size(1) fn sizes(@builtin(subgroup_size) s: u32, @builtin(num_workgroups) n: vec3<u32>) { _ = s + n.x; subgroupBarrier(); }
