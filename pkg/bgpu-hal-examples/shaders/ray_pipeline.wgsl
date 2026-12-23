enable wgpu_ray_tracing_pipeline;

struct Payload { color: vec4<f32> }

@group(0) @binding(0) var output: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(1) var scene: acceleration_structure;

var<ray_payload> payload: Payload;

@ray_generation
fn generate(@builtin(ray_invocation_id) id: vec3<u32>, @builtin(num_ray_invocations) size: vec3<u32>) {
    let at = ((vec2<f32>(id.xy) + 0.5) / vec2<f32>(size.xy) * 2.0 - 1.0) * 1.5;
    payload = Payload(vec4(0.0));
    traceRay(scene, RayDesc(RAY_FLAG_NONE, 0xffu, 0.1, 100.0, vec3(at, 5.0), vec3(0.0, 0.0, -1.0)), &payload);
    textureStore(output, id.xy, payload.color);
}

var<incoming_ray_payload> incoming: Payload;

@miss @incoming_payload(incoming)
fn miss() { incoming.color = vec4(0.1, 0.1, 0.1, 1.0); }

@closest_hit @incoming_payload(incoming)
fn closest_hit(@builtin(instance_custom_data) data: u32, @builtin(hit_barycentrics) corners: vec2<f32>) {
    incoming.color = vec4(corners, f32(data) / 255.0, 1.0);
}
