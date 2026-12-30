// Draws with mesh shaders, by bgpu_mesh.h. `mesh [vulkan|dx12]`.
#include "common.h"
#include "../bgpu_mesh.h"
#include "../bgpu_options.h"
#include <stddef.h>

_Static_assert(sizeof(BGPUMeshLimits) == 48 && offsetof(BGPUMeshLimits, maxMeshOutputLayers) == 44, "BGPUMeshLimits");
_Static_assert(sizeof(BGPUMeshStages) == 56 && offsetof(BGPUMeshStages, task) == 48, "BGPUMeshStages");

// The mesh shader makes a square of one pixel, whose place is the number of its workgroup. The task shader starts two for each workgroup of its own, further down.
static const char *CODE =
    "enable wgpu_mesh_shader;\n"
    "override SHADE = 0.0;\n"
    "struct Vertex { @builtin(position) at: vec4f }\n"
    "struct Face { @builtin(triangle_indices) corners: vec3u }\n"
    "struct Output { @builtin(vertices) vertices: array<Vertex, 4>, @builtin(primitives) primitives: array<Face, 2>, @builtin(vertex_count) vertex_count: u32, @builtin(primitive_count) primitive_count: u32 }\n"
    "struct Payload { row: u32 }\n"
    "var<task_payload> payload: Payload;\n"
    "var<workgroup> output: Output;\n"
    "@group(0) @binding(0) var<uniform> size: vec4f;\n"
    "fn square(at: vec2u) {\n"
    "    output.vertex_count = 4u;\n"
    "    output.primitive_count = 2u;\n"
    "    for (var i = 0u; i < 4u; i++) {\n"
    "        let p = (vec2f(at) + vec2f(f32(i & 1u), f32(i >> 1u))) / size.xy * 2.0 - 1.0;\n"
    "        output.vertices[i].at = vec4f(p.x, -p.y, 0.5, 1.0);\n"
    "    }\n"
    "    output.primitives[0].corners = vec3u(0u, 1u, 2u);\n"
    "    output.primitives[1].corners = vec3u(2u, 1u, 3u);\n"
    "}\n"
    "@mesh(output) @workgroup_size(1) fn alone(@builtin(workgroup_id) id: vec3u) { square(id.xy); }\n"
    "@mesh(output) @workgroup_size(1) fn nothing() { output.vertex_count = 0u; output.primitive_count = 0u; }\n"
    "@task @payload(payload) @workgroup_size(1) fn start(@builtin(workgroup_id) id: vec3u) -> @builtin(mesh_task_size) vec3u { payload.row = id.x + 4u; return vec3u(2u, 1u, 1u); }\n"
    "@mesh(output) @payload(payload) @workgroup_size(1) fn started(@builtin(workgroup_id) id: vec3u) { square(vec2u(id.x, payload.row)); }\n"
    "@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(f32(i & 1u), f32(i >> 1u), 0.5, 1.0); }\n"
    "@fragment fn fs() -> @location(0) vec4f { return vec4f(SHADE, 0.0, 0.0, 1.0); }\n";
enum { SIDE = 8, ROW = 256 };

static WGPUDevice D;
static WGPUQueue Q;
static Heard ERRORS;
static WGPUTexture TARGET;
static WGPUBindGroup GROUP;

static void picture(WGPURenderPipeline p, void (*draw)(WGPURenderPassEncoder), unsigned char *to) {
    WGPUTextureView v = wgpuTextureCreateView(TARGET, NULL);
    WGPUCommandEncoder e = wgpuDeviceCreateCommandEncoder(D, NULL);
    WGPURenderPassColorAttachment color = { .view = v, .depthSlice = WGPU_DEPTH_SLICE_UNDEFINED, .loadOp = WGPULoadOp_Clear, .storeOp = WGPUStoreOp_Store };
    WGPURenderPassEncoder r = wgpuCommandEncoderBeginRenderPass(e, &(WGPURenderPassDescriptor){ .colorAttachmentCount = 1, .colorAttachments = &color });
    wgpuRenderPassEncoderSetPipeline(r, p);
    wgpuRenderPassEncoderSetBindGroup(r, 0, GROUP, 0, NULL);
    draw(r);
    wgpuRenderPassEncoderEnd(r);
    wgpuRenderPassEncoderRelease(r);
    WGPUBuffer b = new_buffer(D, SIDE * ROW, WGPUBufferUsage_CopyDst | WGPUBufferUsage_CopySrc, NULL);
    WGPUExtent3D all = { SIDE, SIDE, 1 };
    wgpuCommandEncoderCopyTextureToBuffer(e, &(WGPUTexelCopyTextureInfo){ .texture = TARGET }, &(WGPUTexelCopyBufferInfo){ .buffer = b, .layout = { .bytesPerRow = ROW, .rowsPerImage = SIDE } }, &all);
    submit(D, Q, e);
    read_back(D, Q, b, 0, SIDE * ROW, to);
    wgpuBufferRelease(b);
    wgpuTextureViewRelease(v);
}
// Whether only the first `columns` pixels of the first `rows` rows from `first` on have this shade.
static int is_filled(unsigned char const *pixels, int columns, int first, int rows, int shade) {
    for (int y = 0; y < SIDE; y++) for (int x = 0; x < SIDE; x++) if (pixels[y * ROW + x * 4] != (x < columns && y >= first && y < first + rows ? shade : 0)) return 0;
    return 1;
}
static WGPUBuffer SIZES, COUNT;
static void direct(WGPURenderPassEncoder r) { bgpu_native_mesh_draw(r, 3, 2, 1); }
static void indirect(WGPURenderPassEncoder r) { bgpu_native_mesh_draw_indirect(r, SIZES, 12, 1); }
static void indirect_count(WGPURenderPassEncoder r) { bgpu_native_mesh_draw_indirect_count(r, SIZES, 0, COUNT, 4, 2); }
static BGPUMeshLimits LIMITS;
static void too_many(WGPURenderPassEncoder r) { bgpu_native_mesh_draw(r, LIMITS.maxMeshWorkgroupsPerDimension + 1, 1, 1); }
static void not_indirect(WGPURenderPassEncoder r) { WGPUBuffer b = new_buffer(D, 12, WGPUBufferUsage_CopyDst, NULL); bgpu_native_mesh_draw_indirect(r, b, 0, 1); wgpuBufferRelease(b); }
static void ordinary(WGPURenderPassEncoder r) { wgpuRenderPassEncoderDraw(r, 3, 1, 0, 0); }
// The whole pass is an error, whose text has `says`.
static void refused_draw(const char *says, WGPURenderPipeline p, void (*draw)(WGPURenderPassEncoder)) {
    ERRORS = (Heard){ 0 };
    WGPUTextureView v = wgpuTextureCreateView(TARGET, NULL);
    WGPUCommandEncoder e = wgpuDeviceCreateCommandEncoder(D, NULL);
    WGPURenderPassColorAttachment color = { .view = v, .depthSlice = WGPU_DEPTH_SLICE_UNDEFINED, .loadOp = WGPULoadOp_Clear, .storeOp = WGPUStoreOp_Store };
    WGPURenderPassEncoder r = wgpuCommandEncoderBeginRenderPass(e, &(WGPURenderPassDescriptor){ .colorAttachmentCount = 1, .colorAttachments = &color });
    wgpuRenderPassEncoderSetPipeline(r, p);
    if (GROUP) wgpuRenderPassEncoderSetBindGroup(r, 0, GROUP, 0, NULL);
    draw(r);
    wgpuRenderPassEncoderEnd(r);
    wgpuRenderPassEncoderRelease(r);
    WGPUCommandBuffer c = wgpuCommandEncoderFinish(e, NULL);
    CHECK(ERRORS.calls == 1 && ERRORS.kind == WGPUErrorType_Validation && strstr(ERRORS.text, says), " but %d without \"%s\": %s", ERRORS.calls, says, ERRORS.text);
    if (c) wgpuCommandBufferRelease(c);
    wgpuCommandEncoderRelease(e);
    wgpuTextureViewRelease(v);
    ERRORS = (Heard){ 0 };
}

// With `count` of the options, and an ordinary limit too.
static WGPUDevice device_with(WGPUAdapter a, size_t count, WGPUFeatureName const *want, size_t wanted, Heard *errors) {
    Heard h = { 0 };
    WGPULimits limits = WGPU_LIMITS_INIT;
    limits.maxBindGroups = 3;
    BGPUDeviceOption option = BGPUDeviceOption_MeshShader;
    WGPUDeviceDescriptor d = WGPU_DEVICE_DESCRIPTOR_INIT;
    d.requiredFeatures = want;
    d.requiredFeatureCount = wanted;
    d.requiredLimits = &limits;
    d.uncapturedErrorCallbackInfo.callback = on_error;
    d.uncapturedErrorCallbackInfo.userdata1 = errors;
    bgpu_native_request_device(a, &d, count, &option, (WGPURequestDeviceCallbackInfo){ .callback = on_device, .userdata1 = &h });
    CHECK(h.status == WGPURequestDeviceStatus_Success && h.made, " but %s", h.text);
    if (!h.made) exit(1);
    CHECK(wgpuDeviceGetLimits(h.made, &limits) == WGPUStatus_Success && limits.maxBindGroups == 3, " but %u", limits.maxBindGroups);
    return h.made;
}
// What is refused is an error of the device, whose text has `says`, and nothing is made.
#define REFUSED(errors, says, ...) do { (errors).calls = 0; __VA_ARGS__; CHECK((errors).calls == 1 && (errors).kind == WGPUErrorType_Validation && strstr((errors).text, says), " but %d: %s", (errors).calls, (errors).text); (errors).calls = 0; } while (0)
// A device without the option can use none of it, though its adapter could.
static void without(WGPUAdapter a) {
    Heard wrongs = { 0 };
    WGPUDevice d = device_with(a, 0, NULL, 0, &wrongs);
    REFUSED(wrongs, "BGPUDeviceOption_MeshShader", CHECK(!bgpu_native_mesh_bind_group_layout(d, &(WGPUBindGroupLayoutDescriptor){ 0 }, NULL)));
    REFUSED(wrongs, "BGPUDeviceOption_MeshShader", CHECK(!bgpu_native_mesh_pipeline(d, &(WGPURenderPipelineDescriptor){ 0 }, &(BGPUMeshStages){ 0 })));
    WGPUTextureDescriptor t = WGPU_TEXTURE_DESCRIPTOR_INIT;
    t.size = (WGPUExtent3D){ 1, 1, 1 };
    t.format = WGPUTextureFormat_RGBA8Unorm;
    t.usage = WGPUTextureUsage_RenderAttachment;
    WGPUTexture target = wgpuDeviceCreateTexture(d, &t);
    WGPUTextureView v = wgpuTextureCreateView(target, NULL);
    WGPUCommandEncoder e = wgpuDeviceCreateCommandEncoder(d, NULL);
    WGPURenderPassColorAttachment color = { .view = v, .depthSlice = WGPU_DEPTH_SLICE_UNDEFINED, .loadOp = WGPULoadOp_Clear, .storeOp = WGPUStoreOp_Store };
    WGPURenderPassEncoder r = wgpuCommandEncoderBeginRenderPass(e, &(WGPURenderPassDescriptor){ .colorAttachmentCount = 1, .colorAttachments = &color });
    WGPUBuffer b = new_buffer(d, 16, WGPUBufferUsage_Indirect, NULL);
    REFUSED(wrongs, "BGPUDeviceOption_MeshShader", bgpu_native_mesh_draw(r, 1, 1, 1));
    REFUSED(wrongs, "BGPUDeviceOption_MeshShader", bgpu_native_mesh_draw_indirect(r, b, 0, 1));
    REFUSED(wrongs, "BGPUDeviceOption_MeshShader", bgpu_native_mesh_draw_indirect_count(r, b, 0, b, 12, 1));
    wgpuRenderPassEncoderEnd(r);
    wgpuRenderPassEncoderRelease(r);
    wgpuCommandEncoderRelease(e);
    wgpuBufferRelease(b);
    wgpuTextureViewRelease(v);
    wgpuTextureRelease(target);
    CHECK(wrongs.calls == 0, " but %s", wrongs.text);
    wgpuDeviceRelease(d);
}

int main(int argc, char **argv) {
    WGPUInstance instance = wgpuCreateInstance(NULL);
    WGPUAdapter a = get_adapter(instance, backend_named(argc > 1 ? argv[1] : NULL));
    static const char *own_names[] = { "limits", "bind_group_layout", "pipeline", "draw", "draw_indirect", "draw_indirect_count" };
    for (size_t i = 0; i < sizeof own_names / sizeof own_names[0]; i++) {
        char name[64];
        snprintf(name, sizeof name, "bgpu_native_mesh_%s", own_names[i]);
        CHECK(!wgpuGetProcAddress(S(name)), " for %s", name);
    }
    if (!bgpu_native_has_option(a, BGPUDeviceOption_MeshShader)) {
        BGPUDeviceOption option = BGPUDeviceOption_MeshShader;
        Heard h = { 0 };
        bgpu_native_request_device(a, NULL, 1, &option, (WGPURequestDeviceCallbackInfo){ .callback = on_device, .userdata1 = &h });
        CHECK(h.calls == 1 && h.status == WGPURequestDeviceStatus_Error && !h.made && h.text[0], " but %s", h.text);
        puts("no mesh shaders");
        return WRONG ? 1 : 77;
    }
    WGPUFeatureName want = (WGPUFeatureName)WGPUNativeFeature_MultiDrawIndirectCount;
    int has_count = wgpuAdapterHasFeature(a, want);
    bgpu_native_mesh_limits(a, NULL);
    bgpu_native_mesh_limits(a, &LIMITS);
    CHECK(LIMITS.maxMeshOutputVertices >= 64 && LIMITS.maxMeshOutputPrimitives >= 64 && LIMITS.maxTaskPayloadSize && LIMITS.maxMeshWorkgroupTotalCount && LIMITS.maxTaskWorkgroupTotalCount);
    D = device_with(a, 1, &want, has_count, &ERRORS);
    // No number of webgpu.h or wgpu.h says that the device has them.
    WGPUSupportedFeatures features = { 0 };
    wgpuDeviceGetFeatures(D, &features);
    for (size_t i = 0; i < features.featureCount; i++) CHECK(features.features[i] != (WGPUFeatureName)0x00030032 && wgpuAdapterHasFeature(a, features.features[i]), " but %x", features.features[i]);
    wgpuSupportedFeaturesFreeMembers(features);
    Q = wgpuDeviceGetQueue(D);

    WGPUTextureDescriptor t = WGPU_TEXTURE_DESCRIPTOR_INIT;
    t.size = (WGPUExtent3D){ SIDE, SIDE, 1 };
    t.format = WGPUTextureFormat_RGBA8Unorm;
    t.usage = WGPUTextureUsage_RenderAttachment | WGPUTextureUsage_CopySrc;
    TARGET = wgpuDeviceCreateTexture(D, &t);
    float size[4] = { SIDE, SIDE };
    WGPUBuffer uniform = new_buffer(D, sizeof size, WGPUBufferUsage_Uniform, size);
    WGPUBindGroupLayoutEntry entry = { .buffer = { .type = WGPUBufferBindingType_Uniform } };
    WGPUBindGroupLayoutDescriptor bindings = { .entryCount = 1, .entries = &entry };
    BGPUMeshVisibility sees = BGPUMeshVisibility_Mesh, both = BGPUMeshVisibility_Task | BGPUMeshVisibility_Mesh, unknown = 4;
    WGPUBindGroupLayout layout = bgpu_native_mesh_bind_group_layout(D, &bindings, &sees);
    WGPUPipelineLayout whole = wgpuDeviceCreatePipelineLayout(D, &(WGPUPipelineLayoutDescriptor){ .bindGroupLayoutCount = 1, .bindGroupLayouts = &layout });
    WGPUBindGroupEntry bound = { .buffer = uniform, .size = sizeof size };
    GROUP = wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = layout, .entryCount = 1, .entries = &bound });

    WGPUShaderModule m = new_shader(D, CODE);
    WGPUColorTargetState color = { .format = WGPUTextureFormat_RGBA8Unorm, .writeMask = WGPUColorWriteMask_All };
    WGPUConstantEntry shade = { .key = S("SHADE"), .value = 1.0 };
    WGPUFragmentState fragment = { .module = m, .entryPoint = S("fs"), .constantCount = 1, .constants = &shade, .targetCount = 1, .targets = &color };
    // There is nothing in `vertex`.
    WGPURenderPipelineDescriptor d = { .label = S("squares"), .layout = whole, .multisample = { .count = 1, .mask = ~0u }, .fragment = &fragment };
    WGPUComputeState start = { .module = m, .entryPoint = S("start") };
    WGPURenderPipeline alone = bgpu_native_mesh_pipeline(D, &d, &(BGPUMeshStages){ .mesh = { .module = m, .entryPoint = S("alone") } });
    WGPURenderPipeline started = bgpu_native_mesh_pipeline(D, &d, &(BGPUMeshStages){ .mesh = { .module = m, .entryPoint = S("started") }, .task = &start });
    CHECK(ERRORS.calls == 0, " but %s", ERRORS.text);

    uint32_t sizes[] = { 5, 1, 1, 2, 2, 1 }, count[] = { 9, 1 };
    SIZES = new_buffer(D, sizeof sizes, WGPUBufferUsage_Indirect, sizes);
    COUNT = new_buffer(D, sizeof count, WGPUBufferUsage_Indirect, count);
    static unsigned char seen[SIDE * ROW];
    picture(alone, direct, seen);
    CHECK(is_filled(seen, 3, 0, 2, 255));
    picture(alone, indirect, seen);
    CHECK(is_filled(seen, 2, 0, 2, 255));
    picture(started, direct, seen);
    // Six workgroups of the task shader start two each, in the rows from the fifth on, by the first number of the six.
    CHECK(is_filled(seen, 2, 4, 3, 255));
    if (has_count) {
        picture(alone, indirect_count, seen);
        CHECK(is_filled(seen, 5, 0, 1, 255));
    }
    CHECK(ERRORS.calls == 0, " but %s", ERRORS.text);

    // Without a layout, the pipeline finds one by itself.
    d.layout = NULL;
    WGPURenderPipeline own = bgpu_native_mesh_pipeline(D, &d, &(BGPUMeshStages){ .mesh = { .module = m, .entryPoint = S("alone") } });
    WGPUBindGroupLayout found = wgpuRenderPipelineGetBindGroupLayout(own, 0);
    WGPUBindGroup given = GROUP;
    GROUP = wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = found, .entryCount = 1, .entries = &bound });
    picture(own, direct, seen);
    CHECK(is_filled(seen, 3, 0, 2, 255) && ERRORS.calls == 0, " but %s", ERRORS.text);
    wgpuBindGroupRelease(GROUP);
    GROUP = given;
    wgpuBindGroupLayoutRelease(found);
    wgpuRenderPipelineRelease(own);
    d.layout = whole;

    // Things that are right by themselves, but not together.
    WGPURenderPipelineDescriptor plain = d;
    plain.vertex = (WGPUVertexState){ .module = m, .entryPoint = S("vs") };
    WGPURenderPipeline standard = wgpuDeviceCreateRenderPipeline(D, &plain);
    CHECK(standard && ERRORS.calls == 0, " but %s", ERRORS.text);
    refused_draw("Wrong pipeline type", standard, direct);
    refused_draw("Wrong pipeline type", standard, indirect);
    refused_draw("Wrong pipeline type", alone, ordinary);
    refused_draw("INDIRECT", alone, not_indirect);
    if (LIMITS.maxMeshWorkgroupsPerDimension != UINT32_MAX) refused_draw("limit", alone, too_many);
    wgpuRenderPipelineRelease(standard);
    // The mesh stage reads what only the vertex stage sees.
    entry.visibility = WGPUShaderStage_Vertex;
    WGPUBindGroupLayout hidden = wgpuDeviceCreateBindGroupLayout(D, &bindings);
    WGPUPipelineLayout blind = wgpuDeviceCreatePipelineLayout(D, &(WGPUPipelineLayoutDescriptor){ .bindGroupLayoutCount = 1, .bindGroupLayouts = &hidden });
    CHECK(hidden && blind && ERRORS.calls == 0, " but %s", ERRORS.text);
    d.layout = blind;
    WGPURenderPipeline none = NULL;
    REFUSED(ERRORS, "isib", none = bgpu_native_mesh_pipeline(D, &d, &(BGPUMeshStages){ .mesh = { .module = m, .entryPoint = S("alone") } }));
    if (none) wgpuRenderPipelineRelease(none);
    d.layout = whole;
    wgpuPipelineLayoutRelease(blind);
    wgpuBindGroupLayoutRelease(hidden);

    // A layout for both stages, and also for an ordinary one.
    entry.visibility = WGPUShaderStage_Fragment;
    WGPUBindGroupLayout wide = bgpu_native_mesh_bind_group_layout(D, &bindings, &both);
    CHECK(wide && ERRORS.calls == 0, " but %s", ERRORS.text);
    wgpuBindGroupLayoutRelease(wide);
    REFUSED(ERRORS, "stages 4", CHECK(!bgpu_native_mesh_bind_group_layout(D, &bindings, &unknown)));
    REFUSED(ERRORS, "missing", CHECK(!bgpu_native_mesh_bind_group_layout(D, &bindings, NULL)));
    REFUSED(ERRORS, "missing", CHECK(!bgpu_native_mesh_bind_group_layout(D, NULL, &sees)));
    REFUSED(ERRORS, "missing", CHECK(!bgpu_native_mesh_bind_group_layout(D, &(WGPUBindGroupLayoutDescriptor){ .entryCount = 1 }, &sees)));
    // The bits that bgpu has for the two stages are none of webgpu.h.
    entry.visibility = (WGPUShaderStage)0x200000000;
    REFUSED(ERRORS, "invalid visibility", CHECK(!wgpuDeviceCreateBindGroupLayout(D, &bindings)));
    REFUSED(ERRORS, "invalid visibility", CHECK(!bgpu_native_mesh_bind_group_layout(D, &bindings, &sees)));

    BGPUMeshStages stages = { .mesh = { .module = m, .entryPoint = S("alone") } }, no_mesh = { .task = &start };
    REFUSED(ERRORS, "missing", CHECK(!bgpu_native_mesh_pipeline(D, NULL, &stages)));
    REFUSED(ERRORS, "missing", CHECK(!bgpu_native_mesh_pipeline(D, &d, NULL)));
    REFUSED(ERRORS, "mesh stage", CHECK(!bgpu_native_mesh_pipeline(D, &d, &no_mesh)));
    stages.task = &(WGPUComputeState){ 0 };
    REFUSED(ERRORS, "task stage", CHECK(!bgpu_native_mesh_pipeline(D, &d, &stages)));
    stages.task = NULL;
    WGPUDepthStencilState depth = { .format = (WGPUTextureFormat)0x7000 };
    d.depthStencil = &depth;
    REFUSED(ERRORS, "depth and stencil", CHECK(!bgpu_native_mesh_pipeline(D, &d, &stages)));
    without(a);
    // The option does not bring the feature that a number of draws in a buffer needs.
    WGPUDevice full = D;
    WGPUTexture target = TARGET;
    D = device_with(a, 1, NULL, 0, &ERRORS);
    TARGET = wgpuDeviceCreateTexture(D, &t);
    given = GROUP;
    GROUP = NULL;
    fragment.module = new_shader(D, CODE);
    d.layout = NULL;
    d.depthStencil = NULL;
    WGPURenderPipeline empty = bgpu_native_mesh_pipeline(D, &d, &(BGPUMeshStages){ .mesh = { .module = fragment.module, .entryPoint = S("nothing") } });
    CHECK(empty && ERRORS.calls == 0, " but %s", ERRORS.text);
    refused_draw("MULTI_DRAW_INDIRECT_COUNT", empty, indirect_count);
    wgpuRenderPipelineRelease(empty);
    wgpuShaderModuleRelease(fragment.module);
    wgpuTextureRelease(TARGET);
    wgpuDeviceRelease(D);
    GROUP = given;
    D = full;
    TARGET = target;
    // Options go together.
    BGPUDeviceOption options[] = { BGPUDeviceOption_MeshShader, BGPUDeviceOption_RayHitVertexReturn, BGPUDeviceOption_LowMemory };
    if (bgpu_native_has_option(a, options[1])) {
        WGPUFeatureName rays = (WGPUFeatureName)WGPUNativeFeature_RayQuery;
        Heard h = { 0 };
        bgpu_native_request_device(a, &(WGPUDeviceDescriptor){ .requiredFeatureCount = 1, .requiredFeatures = &rays }, 3, options, (WGPURequestDeviceCallbackInfo){ .callback = on_device, .userdata1 = &h });
        CHECK(h.status == WGPURequestDeviceStatus_Success && h.made, " but %s", h.text);
        if (h.made) wgpuDeviceRelease(h.made);
    }

    wgpuRenderPipelineRelease(alone);
    wgpuRenderPipelineRelease(started);
    wgpuShaderModuleRelease(m);
    wgpuBindGroupRelease(GROUP);
    wgpuPipelineLayoutRelease(whole);
    wgpuBindGroupLayoutRelease(layout);
    wgpuBufferRelease(uniform);
    wgpuBufferRelease(SIZES);
    wgpuBufferRelease(COUNT);
    wgpuTextureRelease(TARGET);
    wgpuQueueRelease(Q);
    wgpuDeviceRelease(D);
    wgpuAdapterRelease(a);
    wgpuInstanceRelease(instance);
    printf("%d checks, %d wrong, a count in a buffer %s\n", CHECKS, WRONG, has_count ? "too" : "not supported");
    return WRONG != 0;
}
