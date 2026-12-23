var<immediate> x: vec3<u32>;
@compute @workgroup_size(1) fn main() { _ = x.y; }
