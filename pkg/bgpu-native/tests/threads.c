// Many threads make, use and release things of one device at the same time. `threads [vulkan|dx12|gl] [seconds]`.
#include "common.h"
#define THREADS 8
#define WORDS 64

static WGPUInstance I;
static WGPUDevice D;
static WGPUQueue Q;
static WGPUComputePipeline P;
static WGPUBindGroupLayout L;
static WGPURenderPipeline R;
static double UNTIL;
static const char *CODE =
    "@group(0) @binding(0) var<storage, read_write> v: array<u32>;\n@compute @workgroup_size(1) fn main() { v[0] += 1u; }\n"
    "@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0); }\n@fragment fn fs() -> @location(0) vec4f { return vec4f(0.0, 1.0, 0.0, 1.0); }\n";
static void on_scope(WGPUPopErrorScopeStatus s, WGPUErrorType t, WGPUStringView m, void *p, void *q) { UNUSED(q); hear(p, (int)s, m); ((Heard *)p)->kind = (int)t; }

typedef struct { int number, rounds, wrong; } Worker;

// Counts to a number on the GPU, and draws, with things that no other thread has and some that all have.
static int once(int seed) {
    int wrong = 0;
    uint32_t begin[WORDS] = { (uint32_t)seed * 1000 }, steps = 5 + (uint32_t)seed % 300;
    WGPUBuffer b = new_buffer(D, sizeof begin, WGPUBufferUsage_Storage | WGPUBufferUsage_CopySrc | WGPUBufferUsage_CopyDst, begin);
    WGPUBindGroupEntry e = { .buffer = b, .size = WGPU_WHOLE_SIZE };
    WGPUBindGroup g = wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = L, .entryCount = 1, .entries = &e });
    WGPUTextureDescriptor td = WGPU_TEXTURE_DESCRIPTOR_INIT;
    td.size = (WGPUExtent3D){ 64, 4, 1 };
    td.format = WGPUTextureFormat_RGBA8Unorm;
    td.usage = WGPUTextureUsage_RenderAttachment | WGPUTextureUsage_CopySrc;
    WGPUTexture t = wgpuDeviceCreateTexture(D, &td);
    WGPUTextureView v = wgpuTextureCreateView(t, NULL);
    WGPUCommandEncoder c = wgpuDeviceCreateCommandEncoder(D, NULL);
    WGPUComputePassEncoder p = wgpuCommandEncoderBeginComputePass(c, NULL);
    wgpuComputePassEncoderSetPipeline(p, P);
    wgpuComputePassEncoderSetBindGroup(p, 0, g, 0, NULL);
    for (uint32_t i = 0; i < steps; i++) {
        wgpuComputePassEncoderDispatchWorkgroups(p, 1, 1, 1);
        // Given up while other threads' passes are open, and this one is too.
        if (i == 3) { wgpuBindGroupRelease(g); wgpuDevicePoll(D, 0, NULL); }
    }
    wgpuComputePassEncoderEnd(p);
    wgpuComputePassEncoderRelease(p);
    WGPURenderPassColorAttachment a = WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;
    a.view = v;
    a.loadOp = WGPULoadOp_Clear;
    a.storeOp = WGPUStoreOp_Store;
    WGPURenderPassEncoder r = wgpuCommandEncoderBeginRenderPass(c, &(WGPURenderPassDescriptor){ .colorAttachmentCount = 1, .colorAttachments = &a });
    wgpuTextureViewRelease(v);
    wgpuRenderPipelineAddRef(R);
    wgpuRenderPassEncoderSetPipeline(r, R);
    wgpuRenderPassEncoderDraw(r, 3, 1, 0, 0);
    wgpuRenderPassEncoderEnd(r);
    wgpuRenderPassEncoderRelease(r);
    wgpuRenderPipelineRelease(R);
    WGPUBuffer picture = new_buffer(D, 1024, WGPUBufferUsage_CopyDst | WGPUBufferUsage_CopySrc, NULL);
    WGPUTexelCopyTextureInfo from = { .texture = t, .aspect = WGPUTextureAspect_All };
    WGPUTexelCopyBufferInfo to = { .buffer = picture, .layout = { .bytesPerRow = 256, .rowsPerImage = 4 } };
    WGPUExtent3D size = { 64, 4, 1 };
    wgpuCommandEncoderCopyTextureToBuffer(c, &from, &to, &size);
    submit(D, Q, c);
    uint32_t out[WORDS] = { 0 }, seen[256] = { 0 };
    read_back(D, Q, b, 0, sizeof out, out);
    if (out[0] != (uint32_t)seed * 1000 + steps) { wrong++; printf("%u steps from %u came to %u\n", steps, seed * 1000, out[0]); }
    read_back(D, Q, picture, 0, 1024, seen);
    for (int i = 0; i < 256; i++) if (seen[i] != 0xff00ff00u) { wrong++; printf("a pixel is %08x\n", seen[i]); break; }
    // Each thread has error scopes of its own.
    Heard h = { 0 };
    wgpuDevicePushErrorScope(D, WGPUErrorFilter_Validation);
    if (seed % 2) wgpuBufferRelease(wgpuDeviceCreateBuffer(D, &(WGPUBufferDescriptor){ .size = 16, .usage = WGPUBufferUsage_MapRead | WGPUBufferUsage_Storage }));
    wgpuDevicePopErrorScope(D, (WGPUPopErrorScopeCallbackInfo){ .callback = on_scope, .userdata1 = &h });
    if (h.calls != 1 || (h.kind == WGPUErrorType_Validation) != (seed % 2)) { wrong++; printf("a scope of thread %d has %d: %s\n", seed, h.kind, h.text); }
    if (seed % 16 == 0) {
        WGPUShaderModule m = new_shader(D, CODE);
        WGPUComputePipeline x = wgpuDeviceCreateComputePipeline(D, &(WGPUComputePipelineDescriptor){ .compute = { .module = m } });
        wgpuShaderModuleRelease(m);
        wgpuComputePipelineRelease(x);
    }
    wgpuBufferRelease(picture);
    wgpuTextureRelease(t);
    wgpuBufferRelease(b);
    return wrong;
}
THREAD(work) {
    Worker *w = arg;
    while (now() < UNTIL) { w->wrong += once(w->number + THREADS * w->rounds); w->rounds++; }
    THREAD_END;
}
// Releases what another thread took, and polls without a rest.
THREAD(disturb) {
    Worker *w = arg;
    while (now() < UNTIL) {
        wgpuInstanceProcessEvents(I);
        WGPUQueue q = wgpuDeviceGetQueue(D);
        wgpuBufferRelease(new_buffer(D, 256, WGPUBufferUsage_CopyDst, NULL));
        wgpuQueueRelease(q);
        w->rounds++;
    }
    THREAD_END;
}

int main(int n, char **v) {
    I = wgpuCreateInstance(NULL);
    WGPUAdapter a = get_adapter(I, backend_named(n > 1 ? v[1] : "vulkan"));
    Heard errors = { 0 };
    D = get_device(a, NULL, 0, NULL, &errors);
    Q = wgpuDeviceGetQueue(D);
    WGPUShaderModule m = new_shader(D, CODE);
    P = wgpuDeviceCreateComputePipeline(D, &(WGPUComputePipelineDescriptor){ .compute = { .module = m } });
    L = wgpuComputePipelineGetBindGroupLayout(P, 0);
    WGPUColorTargetState t = { .format = WGPUTextureFormat_RGBA8Unorm, .writeMask = WGPUColorWriteMask_All };
    WGPUFragmentState f = { .module = m, .targetCount = 1, .targets = &t };
    WGPURenderPipelineDescriptor rd = WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;
    rd.vertex.module = m;
    rd.fragment = &f;
    R = wgpuDeviceCreateRenderPipeline(D, &rd);
    Worker w[THREADS + 1] = { { 0 } };
    Thread all[THREADS + 1];
    UNTIL = now() + (n > 2 ? atof(v[2]) : 10) * 1e9;
    for (int i = 0; i <= THREADS; i++) { w[i].number = i; all[i] = i < THREADS ? start(work, &w[i]) : start(disturb, &w[i]); }
    int rounds = 0;
    for (int i = 0; i <= THREADS; i++) { join(all[i]); CHECK(w[i].wrong == 0 && w[i].rounds > 0, " in thread %d", i); if (i < THREADS) rounds += w[i].rounds; }
    CHECK(errors.calls == 0, " but %d errors, the last %s", errors.calls, errors.text);
    wgpuRenderPipelineRelease(R);
    wgpuBindGroupLayoutRelease(L);
    wgpuComputePipelineRelease(P);
    wgpuShaderModuleRelease(m);
    wgpuQueueSubmit(Q, 0, NULL);
    wgpuDevicePoll(D, 1, NULL);
    WGPUGlobalReport r;
    wgpuGenerateReport(I, &r);
    CHECK(r.hub.buffers.numAllocated == 0 && r.hub.textures.numAllocated == 0 && r.hub.textureViews.numAllocated == 0 && r.hub.bindGroups.numAllocated == 0 && r.hub.computePipelines.numAllocated == 0 && r.hub.commandBuffers.numAllocated == 0);
    wgpuQueueRelease(Q);
    wgpuDeviceRelease(D);
    wgpuAdapterRelease(a);
    wgpuInstanceRelease(I);
    printf("%d threads, %d rounds and %d of the one that disturbs: %d checks, %d wrong\n", THREADS, rounds, w[THREADS].rounds, CHECKS, WRONG);
    return WRONG != 0;
}
