// Builds acceleration structures with bgpu_rays.h and traces rays through them. `rays [vulkan|dx12]`.
#include "common.h"
#include "../bgpu_rays.h"
#include <math.h>
#include <stddef.h>

_Static_assert(sizeof(BGPUDeviceOption) == 4, "BGPUDeviceOption");
_Static_assert(sizeof(BGPURayLimits) == 20 && sizeof(BGPUTrianglesSize) == 20 && sizeof(BGPUBoxesSize) == 8, "sizes");
_Static_assert(sizeof(BGPUBlasDescriptor) == 64 && offsetof(BGPUBlasDescriptor, trianglesCount) == 32, "BGPUBlasDescriptor");
_Static_assert(sizeof(BGPUTlasDescriptor) == 32 && offsetof(BGPUTlasDescriptor, maxInstances) == 24, "BGPUTlasDescriptor");
_Static_assert(sizeof(BGPUTriangles) == 72 && offsetof(BGPUTriangles, vertexBuffer) == 24 && offsetof(BGPUTriangles, transformBufferOffset) == 64, "BGPUTriangles");
_Static_assert(sizeof(BGPUBoxes) == 32 && offsetof(BGPUBoxes, offset) == 24, "BGPUBoxes");
_Static_assert(sizeof(BGPUBlasBuild) == 40 && sizeof(BGPUTlasBuild) == 24, "builds");
_Static_assert(sizeof(BGPUInstance) == 72 && offsetof(BGPUInstance, customData) == 56, "BGPUInstance");
_Static_assert(sizeof(BGPUTlasLayout) == 16 && offsetof(BGPUTlasLayout, visibility) == 8 && sizeof(BGPUTlasBinding) == 16, "bindings");

// Two rays along z, at x = 0 and x = 10. For each: what it hit first, how far that is, the number of the instance, and how many boxes it met.
static const char *TRACE =
    "enable wgpu_ray_query;\n"
    "@group(0) @binding(0) var<storage, read_write> out: array<vec4f>;\n"
    "@group(0) @binding(1) var all: acceleration_structure;\n"
    "@compute @workgroup_size(1) fn main() {\n"
    "    for (var i = 0u; i < 2u; i++) {\n"
    "        var q: ray_query;\n"
    "        var boxes = 0u;\n"
    "        rayQueryInitialize(&q, all, RayDesc(0u, 0xFFu, 0.1, 100.0, vec3f(f32(i) * 10.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0)));\n"
    "        while (rayQueryProceed(&q)) {\n"
    "            if (rayQueryGetCandidateIntersection(&q).kind == RAY_QUERY_INTERSECTION_AABB) { boxes++; }\n"
    "        }\n"
    "        let hit = rayQueryGetCommittedIntersection(&q);\n"
    "        out[i] = vec4f(f32(hit.kind), hit.t, f32(hit.instance_custom_data), f32(boxes));\n"
    "    }\n"
    "}\n";
// The least corner of the triangle that the first ray hit.
static const char *CORNERS =
    "enable wgpu_ray_query;\n"
    "enable wgpu_ray_query_vertex_return;\n"
    "@group(0) @binding(0) var<storage, read_write> out: vec4f;\n"
    "@group(0) @binding(1) var all: acceleration_structure<vertex_return>;\n"
    "@compute @workgroup_size(1) fn main() {\n"
    "    var q: ray_query<vertex_return>;\n"
    "    rayQueryInitialize(&q, all, RayDesc(0u, 0xFFu, 0.1, 100.0, vec3f(0.0), vec3f(0.0, 0.0, 1.0)));\n"
    "    rayQueryProceed(&q);\n"
    "    let v = getCommittedHitVertexPositions(&q);\n"
    "    out = vec4f(min(min(v[0], v[1]), v[2]), 1.0);\n"
    "}\n";

static WGPUDevice D;
static WGPUQueue Q;
static Heard ERRORS;

static WGPUBuffer input(size_t n, const void *data) {
    WGPUBuffer b = bgpu_native_ray_blas_input(D, &(WGPUBufferDescriptor){ .size = n, .mappedAtCreation = 1 });
    memcpy(wgpuBufferGetMappedRange(b, 0, n), data, n);
    wgpuBufferUnmap(b);
    return b;
}

static WGPUComputePipeline pipeline(const char *code, WGPUPipelineLayout layout) {
    WGPUShaderModule m = new_shader(D, code);
    WGPUComputePipeline p = wgpuDeviceCreateComputePipeline(D, &(WGPUComputePipelineDescriptor){ .layout = layout, .compute = { .module = m, .entryPoint = S("main") } });
    wgpuShaderModuleRelease(m);
    return p;
}
static void run(WGPUComputePipeline p, WGPUBindGroupLayout layout, BGPUTlas all, uint64_t size, float *to) {
    WGPUBuffer out = new_buffer(D, size, WGPUBufferUsage_Storage | WGPUBufferUsage_CopySrc, NULL);
    WGPUBindGroupEntry e = { .binding = 0, .buffer = out, .size = size };
    WGPUBindGroup g = bgpu_native_ray_bind_group(D, &(WGPUBindGroupDescriptor){ .layout = layout, .entryCount = 1, .entries = &e }, 1, &(BGPUTlasBinding){ .binding = 1, .tlas = all });
    WGPUCommandEncoder c = wgpuDeviceCreateCommandEncoder(D, NULL);
    WGPUComputePassEncoder pass = wgpuCommandEncoderBeginComputePass(c, NULL);
    wgpuComputePassEncoderSetPipeline(pass, p);
    wgpuComputePassEncoderSetBindGroup(pass, 0, g, 0, NULL);
    wgpuComputePassEncoderDispatchWorkgroups(pass, 1, 1, 1);
    wgpuComputePassEncoderEnd(pass);
    wgpuComputePassEncoderRelease(pass);
    submit(D, Q, c);
    read_back(D, Q, out, 0, size, to);
    wgpuBindGroupRelease(g);
    wgpuBufferRelease(out);
}
static BGPUInstance placed(BGPUBlas blas, float x, float z, uint32_t number) {
    return (BGPUInstance){ .blas = blas, .transform = { 1, 0, 0, x, 0, 1, 0, 0, 0, 0, 1, z }, .customData = number, .mask = 0xFF };
}

static void refused(WGPUAdapter a, const WGPUDeviceDescriptor *desc, size_t count, const BGPUDeviceOption *options) {
    Heard reply = { 0 };
    WGPURequestDeviceCallbackInfo callback = { .mode = WGPUCallbackMode_AllowSpontaneous, .callback = on_device, .userdata1 = &reply };
    WGPUFuture f = bgpu_native_request_device(a, desc, count, options, callback);
    CHECK(f.id && reply.calls == 1 && !reply.made && reply.status == WGPURequestDeviceStatus_Error && reply.text[0], " but %s", reply.text);
    if (reply.made) wgpuDeviceRelease(reply.made);
}

int main(int argc, char **argv) {
    WGPUInstance instance = wgpuCreateInstance(NULL);
    WGPUAdapter a = get_adapter(instance, backend_named(argc > 1 ? argv[1] : NULL));
    WGPUFeatureName query = (WGPUFeatureName)WGPUNativeFeature_RayQuery;
    CHECK(wgpuGetProcAddress(S("bgpu_native_ray_blas_input")) == NULL);
    CHECK(!wgpuAdapterHasFeature(a, (WGPUFeatureName)0x30033));
    CHECK(!wgpuGetProcAddress(S("bgpu_native_has_option")) && !wgpuGetProcAddress(S("bgpu_native_request_device")));
    BGPUDeviceOption corners_option = BGPUDeviceOption_RayHitVertexReturn;
    BGPUDeviceOption unknown = UINT32_MAX;
    CHECK(!bgpu_native_has_option(a, unknown));
    WGPUDeviceDescriptor desc = WGPU_DEVICE_DESCRIPTOR_INIT;
    desc.uncapturedErrorCallbackInfo.callback = on_error;
    desc.uncapturedErrorCallbackInfo.userdata1 = &ERRORS;
    Heard reply = { 0 };
    WGPURequestDeviceCallbackInfo callback = { .mode = WGPUCallbackMode_AllowSpontaneous, .callback = on_device, .userdata1 = &reply };
    WGPUFuture f = bgpu_native_request_device(a, &desc, 0, NULL, callback);
    CHECK(f.id && reply.calls == 1 && reply.status == WGPURequestDeviceStatus_Success && reply.made, " but %s", reply.text);
    if (!reply.made) return 1;
    WGPUDevice plain = reply.made;
    CHECK(!wgpuDeviceHasFeature(plain, query));
    WGPUBufferDescriptor input_desc = { .size = 32, .usage = WGPUBufferUsage_CopyDst };
    CHECK(!bgpu_native_ray_blas_input(plain, &input_desc) && ERRORS.calls == 1 && ERRORS.kind == WGPUErrorType_Validation);
    BGPUTlas denied = bgpu_native_ray_tlas(plain, &(BGPUTlasDescriptor){ .maxInstances = 1 });
    CHECK(ERRORS.calls == 2 && ERRORS.kind == WGPUErrorType_Validation);
    ERRORS = (Heard){ 0 };
    wgpuDeviceRelease(plain);
    bgpu_native_ray_tlas_release(denied);
    refused(a, NULL, 1, &corners_option);
    desc.requiredFeatureCount = 1;
    refused(a, &desc, 0, NULL);
    desc.requiredFeatures = &query;
    refused(a, &desc, 1, NULL);
    refused(a, &desc, 1, &unknown);
    refused(a, &desc, 2, (BGPUDeviceOption[]){ corners_option, corners_option });
    BGPUDeviceOption low_memory = BGPUDeviceOption_LowMemory;
    CHECK(bgpu_native_has_option(a, low_memory));
    refused(a, NULL, 2, (BGPUDeviceOption[]){ low_memory, low_memory });
    reply = (Heard){ 0 };
    f = bgpu_native_request_device(a, NULL, 1, &low_memory, callback);
    CHECK(f.id && reply.calls == 1 && reply.status == WGPURequestDeviceStatus_Success && reply.made, " but %s", reply.text);
    if (reply.made) wgpuDeviceRelease(reply.made);
    int has_corners = bgpu_native_has_option(a, corners_option);
    if (!has_corners) refused(a, &desc, 1, &corners_option);
    if (!wgpuAdapterHasFeature(a, query)) {
        wgpuAdapterRelease(a);
        wgpuInstanceRelease(instance);
        puts("no ray queries");
        return WRONG ? 1 : 77;
    }
    BGPURayLimits limits = { 0 };
    bgpu_native_ray_limits(a, &limits);
    CHECK(limits.maxBlasPrimitiveCount >= 1 << 16 && limits.maxBlasGeometryCount && limits.maxTlasInstanceCount >= 1 << 16 &&
          limits.maxTlasPerShaderStage && limits.maxBuffersAndAccelerationStructuresPerShaderStage);
    WGPULimits required = WGPU_LIMITS_INIT;
    D = get_device(a, &query, 1, &required, &ERRORS);
    CHECK(wgpuDeviceHasFeature(D, query));
    denied = bgpu_native_ray_tlas(D, &(BGPUTlasDescriptor){ .maxInstances = 1, .flags = BGPUAcceleration_AllowRayHitVertexReturn });
    CHECK(ERRORS.calls == 1 && ERRORS.kind == WGPUErrorType_Validation);
    bgpu_native_ray_tlas_release(denied);
    ERRORS = (Heard){ 0 };
    CHECK(!wgpuDeviceCreateBuffer(D, &(WGPUBufferDescriptor){ .size = 32, .usage = UINT64_C(1) << 32 }));
    CHECK(ERRORS.calls == 1 && ERRORS.kind == WGPUErrorType_Validation);
    ERRORS = (Heard){ 0 };
    WGPUBuffer probe = bgpu_native_ray_blas_input(D, &input_desc);
    CHECK(probe && wgpuBufferGetUsage(probe) == WGPUBufferUsage_CopyDst);
    wgpuBufferRelease(probe);
    if (has_corners) {
        wgpuDeviceRelease(D);
        desc.requiredLimits = &required;
        reply = (Heard){ 0 };
        f = bgpu_native_request_device(a, &desc, 1, &corners_option, callback);
        CHECK(f.id && reply.calls == 1 && reply.status == WGPURequestDeviceStatus_Success && reply.made, " but %s", reply.text);
        if (!reply.made) return 1;
        D = reply.made;
    }
    CHECK(!wgpuDeviceHasFeature(D, (WGPUFeatureName)0x30033));
    WGPUSupportedFeatures enabled = { 0 };
    wgpuDeviceGetFeatures(D, &enabled);
    for (size_t i = 0; i < enabled.featureCount; ++i) CHECK(enabled.features[i] != (WGPUFeatureName)0x30033);
    wgpuSupportedFeaturesFreeMembers(enabled);
    Q = wgpuDeviceGetQueue(D);

    // A triangle at z = 5, with indices from the second on, and a box from z = 1 to z = 2.
    float corners[] = { 9, 9, 9, -1, -1, 5, 1, -1, 5, 0, 1, 5 }, box[] = { -1, -1, 1, 1, 1, 2 };
    uint32_t order[] = { 0, 0, 0, 1, 2, 3 };
    WGPUBuffer vertices = input(sizeof corners, corners), indices = input(sizeof order, order);
    WGPUBuffer box_buffer = input(sizeof box, box);
    BGPUTrianglesSize triangle = { .vertexFormat = WGPUVertexFormat_Float32x3, .vertexCount = 4, .indexFormat = WGPUIndexFormat_Uint32, .indexCount = 3, .flags = BGPUGeometry_Opaque };
    BGPUBoxesSize one_box = { .count = 1 };
    uint32_t flags = BGPUAcceleration_PreferFastTrace | BGPUAcceleration_AllowCompaction | (has_corners ? BGPUAcceleration_AllowRayHitVertexReturn : 0);
    BGPUBlas triangles = bgpu_native_ray_blas(D, &(BGPUBlasDescriptor){ .label = S("triangles"), .flags = flags, .trianglesCount = 1, .triangles = &triangle });
    BGPUBlas boxes = bgpu_native_ray_blas(D, &(BGPUBlasDescriptor){ .label = S("boxes"), .flags = flags, .boxesCount = 1, .boxes = &one_box });
    BGPUTlas all = bgpu_native_ray_tlas(D, &(BGPUTlasDescriptor){ .label = S("all"), .maxInstances = 4, .flags = BGPUAcceleration_PreferFastTrace });

    // The second instance is left out, and the ray at x = 10 first meets the triangle that is moved there, and then the box.
    BGPUInstance places[] = { placed(triangles, 0, 0, 7), placed(NULL, 0, -4, 1), placed(triangles, 10, 3, 8), placed(boxes, 10, 0, 9) };
    BGPUTriangles t = { .size = triangle, .vertexBuffer = vertices, .vertexStride = 12, .indexBuffer = indices, .firstIndex = 3 };
    BGPUBoxes b = { .size = one_box, .buffer = box_buffer, .stride = 24 };
    BGPUBlasBuild bottom[] = { { .blas = triangles, .trianglesCount = 1, .triangles = &t }, { .blas = boxes, .boxesCount = 1, .boxes = &b } };
    BGPUTlasBuild top = { .tlas = all, .instanceCount = 4, .instances = places };
    WGPUCommandEncoder e = wgpuDeviceCreateCommandEncoder(D, NULL);
    CHECK(wgpuBufferGetUsage(vertices) == WGPUBufferUsage_None);
    CHECK(!bgpu_native_ray_blas(D, &(BGPUBlasDescriptor){ .trianglesCount = 1 }));
    CHECK(!bgpu_native_ray_tlas(D, &(BGPUTlasDescriptor){ .flags = 0x100, .maxInstances = 1 }));
    CHECK(!bgpu_native_ray_blas(D, &(BGPUBlasDescriptor){ .flags = BGPUAcceleration_PreferFastBuild | BGPUAcceleration_PreferFastTrace, .trianglesCount = 1, .triangles = &triangle }));
    CHECK(!bgpu_native_ray_bind_group_layout(D, &(WGPUBindGroupLayoutDescriptor){ 0 }, 1, NULL));
    bgpu_native_ray_build(e, 1, NULL, 0, NULL);
    BGPUInstance bad_instance = placed(triangles, 0, 0, 1);
    bad_instance.flags = BGPUInstance_ForceOpaque | BGPUInstance_ForceNoOpaque;
    bgpu_native_ray_build(e, 0, NULL, 1, &(BGPUTlasBuild){ .tlas = all, .instanceCount = 1, .instances = &bad_instance });
    CHECK(ERRORS.calls == 6 && ERRORS.kind == WGPUErrorType_Validation, " but %d: %s", ERRORS.calls, ERRORS.text);
    ERRORS = (Heard){ 0 };
    // A build cannot silently discard one kind of geometry, even when the other matches.
    BGPUBlasBuild mixed = { .blas = boxes, .trianglesCount = 1, .triangles = &t, .boxesCount = 1, .boxes = &b };
    bgpu_native_ray_build(e, 1, &mixed, 0, NULL);
    CHECK(ERRORS.calls == 1 && ERRORS.kind == WGPUErrorType_Validation && strstr(ERRORS.text, "not both"), " but %s", ERRORS.text);
    ERRORS = (Heard){ 0 };
    // Only Undefined means that a triangle has no indices.
    BGPUTrianglesSize bad = { .vertexFormat = WGPUVertexFormat_Float32x3, .vertexCount = 3, .indexFormat = WGPUIndexFormat_Force32 };
    BGPUBlas invalid = bgpu_native_ray_blas(D, &(BGPUBlasDescriptor){ .trianglesCount = 1, .triangles = &bad });
    CHECK(!invalid && ERRORS.calls == 1 && ERRORS.kind == WGPUErrorType_Validation && strstr(ERRORS.text, "index format"), " but %s", ERRORS.text);
    bgpu_native_ray_blas_release(invalid);
    ERRORS = (Heard){ 0 };
    wgpuCommandEncoderRelease(e);
    e = wgpuDeviceCreateCommandEncoder(D, NULL);
    bgpu_native_ray_build(e, 2, bottom, 1, &top);
    submit(D, Q, e);
    CHECK(ERRORS.calls == 0, " but %s", ERRORS.text);

    // Once with the layout that the shader has by itself, and once with one made here.
    float seen[8] = { 0 };
    WGPUComputePipeline trace = pipeline(TRACE, NULL);
    WGPUBindGroupLayout layout = wgpuComputePipelineGetBindGroupLayout(trace, 0);
    run(trace, layout, all, sizeof seen, seen);
    CHECK(seen[0] == 1 && fabsf(seen[1] - 5) < 1e-3f && seen[2] == 7 && seen[3] == 0, " but %f %f %f %f", seen[0], seen[1], seen[2], seen[3]);
    CHECK(seen[4] == 1 && fabsf(seen[5] - 8) < 1e-3f && seen[6] == 8 && seen[7] == 1, " but %f %f %f %f", seen[4], seen[5], seen[6], seen[7]);
    wgpuBindGroupLayoutRelease(layout);
    wgpuComputePipelineRelease(trace);
    CHECK(ERRORS.calls == 0, " but %s", ERRORS.text);

    WGPUBindGroupLayoutEntry storage = { .binding = 0, .visibility = WGPUShaderStage_Compute, .buffer = { .type = WGPUBufferBindingType_Storage } };
    WGPUBindGroupLayoutDescriptor with_storage = { .entryCount = 1, .entries = &storage };
    layout = bgpu_native_ray_bind_group_layout(D, &with_storage, 1, &(BGPUTlasLayout){ .binding = 1, .visibility = WGPUShaderStage_Compute });
    WGPUPipelineLayout whole = wgpuDeviceCreatePipelineLayout(D, &(WGPUPipelineLayoutDescriptor){ .bindGroupLayoutCount = 1, .bindGroupLayouts = &layout });
    trace = pipeline(TRACE, whole);

    // A smaller copy of the triangles takes their place.
    CHECK(bgpu_native_ray_compact(triangles) == NULL, " before it was asked for");
    bgpu_native_ray_prepare_compaction(triangles);
    wgpuDevicePoll(D, 1, NULL);
    BGPUBlas small = bgpu_native_ray_compact(triangles);
    CHECK(small != NULL && ERRORS.calls == 0, " but %s", ERRORS.text);
    if (small) {
        places[0].blas = places[2].blas = small;
        places[3].blas = NULL;
        bgpu_native_ray_blas_release(triangles);
        bgpu_native_ray_blas_release(boxes);
        e = wgpuDeviceCreateCommandEncoder(D, NULL);
        bgpu_native_ray_build(e, 0, NULL, 1, &top);
        submit(D, Q, e);
        run(trace, layout, all, sizeof seen, seen);
        CHECK(seen[0] == 1 && fabsf(seen[1] - 5) < 1e-3f && seen[2] == 7 && seen[3] == 0, " but %f %f %f %f", seen[0], seen[1], seen[2], seen[3]);
        CHECK(seen[4] == 1 && fabsf(seen[5] - 8) < 1e-3f && seen[6] == 8 && seen[7] == 0, " but %f %f %f %f", seen[4], seen[5], seen[6], seen[7]);
        CHECK(ERRORS.calls == 0, " but %s", ERRORS.text);
    }

    // The triangle moves away, and the second build changes the first in place.
    float farther[] = { 9, 9, 9, -1, -1, 9, 1, -1, 9, 0, 1, 9 };
    WGPUBuffer moved = input(sizeof farther, farther);
    BGPUTrianglesSize room = triangle;
    room.indexCount = 6;
    BGPUBlas moving = bgpu_native_ray_blas(D, &(BGPUBlasDescriptor){ .flags = BGPUAcceleration_AllowUpdate, .preferUpdate = 1, .stablePrimitiveActivity = 1, .stableIndices = 1, .trianglesCount = 1, .triangles = &room });
    BGPUInstance here = placed(moving, 0, 0, 3);
    BGPUBlasBuild move = { .blas = moving, .trianglesCount = 1, .triangles = &t };
    for (int i = 0; i < 2; i++) {
        t.vertexBuffer = i ? moved : vertices;
        e = wgpuDeviceCreateCommandEncoder(D, NULL);
        bgpu_native_ray_build(e, 1, &move, 1, &(BGPUTlasBuild){ .tlas = all, .instanceCount = 1, .instances = &here });
        submit(D, Q, e);
        run(trace, layout, all, sizeof seen, seen);
        CHECK(seen[0] == 1 && fabsf(seen[1] - (i ? 9 : 5)) < 1e-3f && seen[2] == 3, " but %f %f %f", seen[0], seen[1], seen[2]);
    }
    // Only an update is refused if a build with other counts gets ahead of it.
    WGPUCommandBuffer late[2];
    for (int i = 0; i < 2; i++) {
        t.size.indexCount = i ? 6 : 3;
        t.firstIndex = i ? 0 : 3;
        e = wgpuDeviceCreateCommandEncoder(D, NULL);
        bgpu_native_ray_build(e, 1, &move, 0, NULL);
        late[i] = wgpuCommandEncoderFinish(e, NULL);
        wgpuCommandEncoderRelease(e);
    }
    wgpuQueueSubmit(Q, 1, &late[1]);
    CHECK(ERRORS.calls == 0, " but %s", ERRORS.text);
    wgpuQueueSubmit(Q, 1, &late[0]);
    CHECK(ERRORS.calls == 1 && ERRORS.kind == WGPUErrorType_Validation && strstr(ERRORS.text, "other sizes"), " but %d: %s", ERRORS.calls, ERRORS.text);
    ERRORS = (Heard){ 0 };
    wgpuCommandBufferRelease(late[0]);
    wgpuCommandBufferRelease(late[1]);
    bgpu_native_ray_blas_release(moving);
    wgpuBufferRelease(moved);
    wgpuPipelineLayoutRelease(whole);
    wgpuBindGroupLayoutRelease(layout);
    wgpuComputePipelineRelease(trace);

    if (has_corners) {
        layout = bgpu_native_ray_bind_group_layout(D, &with_storage, 1, &(BGPUTlasLayout){ .binding = 1, .vertexReturn = 1, .visibility = WGPUShaderStage_Compute });
        whole = wgpuDeviceCreatePipelineLayout(D, &(WGPUPipelineLayoutDescriptor){ .bindGroupLayoutCount = 1, .bindGroupLayouts = &layout });
        BGPUTlas with_corners = bgpu_native_ray_tlas(D, &(BGPUTlasDescriptor){ .maxInstances = 1, .flags = BGPUAcceleration_AllowRayHitVertexReturn });
        e = wgpuDeviceCreateCommandEncoder(D, NULL);
        bgpu_native_ray_build(e, 0, NULL, 1, &(BGPUTlasBuild){ .tlas = with_corners, .instanceCount = 1, .instances = places });
        submit(D, Q, e);
        WGPUComputePipeline p = pipeline(CORNERS, whole);
        run(p, layout, with_corners, 16, seen);
        CHECK(seen[0] == -1 && seen[1] == -1 && seen[2] == 5 && seen[3] == 1, " but %f %f %f %f", seen[0], seen[1], seen[2], seen[3]);
        CHECK(ERRORS.calls == 0, " but %s", ERRORS.text);
        wgpuComputePipelineRelease(p);
        bgpu_native_ray_tlas_release(with_corners);
        wgpuPipelineLayoutRelease(whole);
        wgpuBindGroupLayoutRelease(layout);
    }

    // What is wrong is an error of the device, as elsewhere.
    CHECK(bgpu_native_ray_blas(D, &(BGPUBlasDescriptor){ .trianglesCount = 1, .triangles = &triangle, .boxesCount = 1, .boxes = &one_box }) == NULL);
    CHECK(ERRORS.calls == 1 && ERRORS.kind == WGPUErrorType_Validation && strstr(ERRORS.text, "not both"), " but %s", ERRORS.text);
    BGPUInstance many[5] = { places[0], places[0], places[0], places[0], places[0] };
    e = wgpuDeviceCreateCommandEncoder(D, NULL);
    bgpu_native_ray_build(e, 0, NULL, 1, &(BGPUTlasBuild){ .tlas = all, .instanceCount = 5, .instances = many });
    submit(D, Q, e);
    CHECK(ERRORS.calls >= 2 && ERRORS.kind == WGPUErrorType_Validation, " but %d: %s", ERRORS.calls, ERRORS.text);

    bgpu_native_ray_tlas_release(all);
    if (!small) {
        bgpu_native_ray_blas_release(triangles);
        bgpu_native_ray_blas_release(boxes);
    }
    bgpu_native_ray_blas_release(small);
    wgpuBufferRelease(vertices);
    wgpuBufferRelease(indices);
    wgpuBufferRelease(box_buffer);
    wgpuQueueRelease(Q);
    wgpuDeviceRelease(D);
    wgpuAdapterRelease(a);
    wgpuInstanceRelease(instance);
    printf("%d checks, %d wrong, corners %s\n", CHECKS, WRONG, has_corners ? "too" : "not supported");
    return WRONG != 0;
}
