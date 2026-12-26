// Makes and releases 100,000 of each kind of thing, and 50,000 passes, until the memory no longer grows. `churn [vulkan|dx12|gl] [how many]`.
#include "common.h"

static WGPUDevice D;
static WGPUQueue Q;
static WGPUShaderModule M;
static WGPUBindGroupLayout L;
static WGPUBuffer B;
static WGPUTexture T;
static WGPUTextureView V;
static WGPUComputePipeline P;

static void buffers(void) { wgpuBufferRelease(new_buffer(D, 256, WGPUBufferUsage_CopyDst, NULL)); }
static void views(void) { wgpuTextureViewRelease(wgpuTextureCreateView(T, NULL)); }
static void samplers(void) { wgpuSamplerRelease(wgpuDeviceCreateSampler(D, NULL)); }
static void groups(void) {
    WGPUBindGroupEntry e = { .buffer = B, .size = 16 };
    wgpuBindGroupRelease(wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .label = S("a group with a label"), .layout = L, .entryCount = 1, .entries = &e }));
}
static void layouts(void) {
    WGPUBindGroupLayoutEntry e = WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT;
    e.visibility = WGPUShaderStage_Compute;
    e.buffer.type = WGPUBufferBindingType_Uniform;
    WGPUBindGroupLayout l = wgpuDeviceCreateBindGroupLayout(D, &(WGPUBindGroupLayoutDescriptor){ .entryCount = 1, .entries = &e });
    wgpuPipelineLayoutRelease(wgpuDeviceCreatePipelineLayout(D, &(WGPUPipelineLayoutDescriptor){ .bindGroupLayoutCount = 1, .bindGroupLayouts = &l }));
    wgpuBindGroupLayoutRelease(l);
}
static void owners(void) {
    wgpuQueueRelease(wgpuDeviceGetQueue(D));
    wgpuDeviceAddRef(D);
    wgpuDeviceRelease(D);
    WGPULimits l = WGPU_LIMITS_INIT;
    wgpuDeviceGetLimits(D, &l);
}
static void on_scope(WGPUPopErrorScopeStatus s, WGPUErrorType t, WGPUStringView m, void *p, void *q) { UNUSED(s); UNUSED(t); UNUSED(m); UNUSED(q); ++*(int *)p; }
static void scopes(void) {
    int n = 0;
    wgpuDevicePushErrorScope(D, WGPUErrorFilter_Validation);
    wgpuBufferRelease(wgpuDeviceCreateBuffer(D, &(WGPUBufferDescriptor){ .size = 16, .usage = WGPUBufferUsage_MapRead | WGPUBufferUsage_Storage }));
    wgpuDevicePopErrorScope(D, (WGPUPopErrorScopeCallbackInfo){ .callback = on_scope, .userdata1 = &n });
}
static void passes(void) {
    WGPUCommandEncoder c = wgpuDeviceCreateCommandEncoder(D, NULL);
    WGPURenderPassColorAttachment a = WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;
    a.view = V;
    a.loadOp = WGPULoadOp_Clear;
    a.storeOp = WGPUStoreOp_Store;
    WGPURenderPassEncoder r = wgpuCommandEncoderBeginRenderPass(c, &(WGPURenderPassDescriptor){ .colorAttachmentCount = 1, .colorAttachments = &a });
    wgpuRenderPassEncoderEnd(r);
    wgpuRenderPassEncoderRelease(r);
    submit(D, Q, c);
}
static int WAITS;
static void on_done(WGPUQueueWorkDoneStatus s, WGPUStringView m, void *p, void *q) { UNUSED(s); UNUSED(m); UNUSED(p); UNUSED(q); WAITS++; }
static void waits(void) { wgpuQueueOnSubmittedWorkDone(Q, (WGPUQueueWorkDoneCallbackInfo){ .callback = on_done }); wgpuDevicePoll(D, 0, NULL); }
static void bundles(void) {
    WGPUTextureFormat f = WGPUTextureFormat_RGBA8Unorm;
    WGPURenderBundleEncoderDescriptor d = WGPU_RENDER_BUNDLE_ENCODER_DESCRIPTOR_INIT;
    d.colorFormatCount = 1;
    d.colorFormats = &f;
    WGPURenderBundleEncoder e = wgpuDeviceCreateRenderBundleEncoder(D, &d);
    wgpuRenderBundleRelease(wgpuRenderBundleEncoderFinish(e, NULL));
    wgpuRenderBundleEncoderRelease(e);
}
static void shaders(void) { wgpuShaderModuleRelease(new_shader(D, "@compute @workgroup_size(1) fn main() {}")); }

int main(int n, char **v) {
    int many = n > 2 ? atoi(v[2]) : 100000;
    WGPUInstance i = wgpuCreateInstance(NULL);
    WGPUAdapter a = get_adapter(i, backend_named(n > 1 ? v[1] : "vulkan"));
    Heard errors = { 0 };
    D = get_device(a, NULL, 0, NULL, &errors);
    Q = wgpuDeviceGetQueue(D);
    M = new_shader(D, "@group(0) @binding(0) var<uniform> u: vec4f;\n@compute @workgroup_size(1) fn main() { _ = u; }\n");
    P = wgpuDeviceCreateComputePipeline(D, &(WGPUComputePipelineDescriptor){ .compute = { .module = M } });
    L = wgpuComputePipelineGetBindGroupLayout(P, 0);
    B = new_buffer(D, 16, WGPUBufferUsage_Uniform, NULL);
    WGPUTextureDescriptor td = WGPU_TEXTURE_DESCRIPTOR_INIT;
    td.size = (WGPUExtent3D){ 4, 4, 1 };
    td.format = WGPUTextureFormat_RGBA8Unorm;
    td.usage = WGPUTextureUsage_RenderAttachment;
    T = wgpuDeviceCreateTexture(D, &td);
    V = wgpuTextureCreateView(T, NULL);
    struct { const char *name; void (*make)(void); int part; } kinds[] = {
        { "buffers", buffers, 1 }, { "texture views", views, 1 }, { "samplers", samplers, 1 }, { "bind groups", groups, 1 }, { "layouts", layouts, 1 }, { "queues", owners, 1 }, { "error scopes", scopes, 1 },
        { "bundles", bundles, 1 }, { "shaders", shaders, 1 }, { "callbacks", waits, 1 }, { "submitted passes", passes, 2 },
    };
    for (size_t k = 0; k < sizeof kinds / sizeof kinds[0]; k++) {
        int all = many / kinds[k].part, rounds = 0;
        long grown, first = memory();
        // Drivers and allocators keep some memory for what comes, up to a point. What is lost grows in every round.
        do {
            long before = memory();
            for (int x = 0; x < all; x++) {
                kinds[k].make();
                if (x % 200 == 199) { if (kinds[k].part > 1) wgpuQueueSubmit(Q, 0, NULL); wgpuDevicePoll(D, 1, NULL); }
            }
            grown = memory() - before;
            rounds++;
        } while (grown * 1024 > (long)all * 8 + 512 * 1024 && rounds < 12);
        printf("%-18s %7d: %6ld KiB more, %ld of them in the last of %d rounds\n", kinds[k].name, all * rounds, memory() - first, grown, rounds);
        fflush(stdout);
        CHECK(rounds < 12, " for %s", kinds[k].name);
        if (kinds[k].make == waits) CHECK(WAITS == all * rounds, " but %d", WAITS);
    }
    wgpuDevicePoll(D, 1, NULL);
    CHECK(errors.calls == 0, " but %s", errors.text);
    WGPUGlobalReport r;
    wgpuGenerateReport(i, &r);
    CHECK(r.hub.buffers.numAllocated == 1 && r.hub.textureViews.numAllocated == 1 && r.hub.bindGroups.numAllocated == 0 && r.hub.shaderModules.numAllocated == 1 && r.hub.renderBundles.numAllocated == 0 && r.hub.samplers.numAllocated == 0);
    wgpuTextureViewRelease(V); wgpuTextureRelease(T); wgpuBufferRelease(B); wgpuBindGroupLayoutRelease(L); wgpuComputePipelineRelease(P); wgpuShaderModuleRelease(M);
    wgpuQueueRelease(Q); wgpuDeviceRelease(D); wgpuAdapterRelease(a); wgpuInstanceRelease(i);
    printf("%d checks, %d wrong\n", CHECKS, WRONG);
    return WRONG != 0;
}
