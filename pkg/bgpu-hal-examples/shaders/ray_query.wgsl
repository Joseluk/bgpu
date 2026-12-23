enable wgpu_ray_query;

@group(0) @binding(0) var output: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(1) var scene: acceleration_structure;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<f32>(textureDimensions(output));
    let at = ((vec2<f32>(id.xy) + 0.5) / size * 2.0 - 1.0) * 1.5;
    var query: ray_query;
    rayQueryInitialize(&query, scene, RayDesc(0u, 0xFFu, 0.1, 100.0, vec3(at, 5.0), vec3(0.0, 0.0, -1.0)));
    loop {
        if !rayQueryProceed(&query) { break; }
    }
    let hit = rayQueryGetCommittedIntersection(&query);
    var color = vec4(0.1, 0.1, 0.1, 1.0);
    if hit.kind != RAY_QUERY_INTERSECTION_NONE {
        color = vec4(hit.barycentrics, f32(hit.instance_custom_data) / 255.0, 1.0);
    }
    textureStore(output, id.xy, color);
}
