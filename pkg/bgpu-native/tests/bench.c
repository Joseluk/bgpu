// What the library itself costs, without waiting for the GPU: the best of several rounds, in nanoseconds for each call, or milliseconds for one-off work.
// `bench [vulkan|dx12|gl] [a large shader in WGSL]`. It uses nothing that wgpu-native does not have, so both can be timed.
#include "common.h"

static char *load(const char *n) {
    FILE *f = fopen(n, "rb");
    if (!f) return NULL;
    fseek(f, 0, SEEK_END);
    long z = ftell(f);
    rewind(f);
    char *b = malloc(z + 1);
    fread(b, 1, z, f);
    b[z] = 0;
    fclose(f);
    return b;
}
static const char *CODE =
    "struct U { c: vec4f }\n@group(0) @binding(0) var<uniform> u: U;\n@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(f32(i) * "
    "0.001, 0.0, 0.0, 1.0); }\n@fragment fn fs() -> @location(0) vec4f { return u.c; }\n@compute @workgroup_size(1) fn cs() { }\n";
#define BEST(name, unit, per, rounds, setup, body, after)                                                                                                                \
    {                                                                                                                                                                    \
        double best = 1e30;                                                                                                                                              \
        for (int r_ = 0; r_ < rounds; r_++) {                                                                                                                            \
            setup;                                                                                                                                                       \
            double t_ = now();                                                                                                                                           \
            body;                                                                                                                                                        \
            double e_ = (now() - t_) / (per);                                                                                                                            \
            after;                                                                                                                                                       \
            if (e_ < best) best = e_;                                                                                                                                    \
        }                                                                                                                                                                \
        printf("%s\t%.3f\t%s\n", name, best, unit);                                                                                                                      \
        fflush(stdout);                                                                                                                                                  \
    }
int main(int n, char **v) {
    double t0 = now();
    WGPUInstance i = wgpuCreateInstance(NULL);
    WGPUAdapter a = get_adapter(i, backend_named(n > 1 ? v[1] : "vulkan"));
    Heard errors = {0};
    WGPUDevice d = get_device(a, NULL, 0, NULL, &errors);
    printf("open a device\t%.3f\tms\n", (now() - t0) / 1e6);
    WGPUQueue q = wgpuDeviceGetQueue(d);
    WGPUShaderSourceWGSL src = {0};
    src.chain.sType = WGPUSType_ShaderSourceWGSL;
    src.code = S(CODE);
    WGPUShaderModuleDescriptor md = {0};
    md.nextInChain = &src.chain;
    WGPUShaderModule m = wgpuDeviceCreateShaderModule(d, &md);
    char *big = n > 2 ? load(v[2]) : NULL;
    if (big) {
        src.code = S(big);
        WGPUShaderModule x = NULL;
        BEST("compile a large shader", "ms", 1e6, 12, , x = wgpuDeviceCreateShaderModule(d, &md), wgpuShaderModuleRelease(x));
    }
    WGPUTextureDescriptor td = WGPU_TEXTURE_DESCRIPTOR_INIT;
    td.size = (WGPUExtent3D){256, 256, 1};
    td.format = WGPUTextureFormat_RGBA8Unorm;
    td.usage = WGPUTextureUsage_RenderAttachment;
    td.dimension = WGPUTextureDimension_2D;
    WGPUTexture t = wgpuDeviceCreateTexture(d, &td);
    WGPUTextureView tv = wgpuTextureCreateView(t, NULL);
    WGPUBufferDescriptor bd = {0};
    bd.size = 65536;
    bd.usage = WGPUBufferUsage_Uniform | WGPUBufferUsage_CopyDst;
    WGPUBuffer b = wgpuDeviceCreateBuffer(d, &bd);
    WGPUBindGroupLayoutEntry le = WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT;
    le.visibility = WGPUShaderStage_Vertex | WGPUShaderStage_Fragment;
    le.buffer.type = WGPUBufferBindingType_Uniform;
    le.buffer.hasDynamicOffset = 1;
    le.buffer.minBindingSize = 16;
    WGPUBindGroupLayoutDescriptor ld = {0};
    ld.entryCount = 1;
    ld.entries = &le;
    WGPUBindGroupLayout gl = wgpuDeviceCreateBindGroupLayout(d, &ld);
    WGPUPipelineLayoutDescriptor pd = {0};
    pd.bindGroupLayoutCount = 1;
    pd.bindGroupLayouts = &gl;
    WGPUPipelineLayout pl = wgpuDeviceCreatePipelineLayout(d, &pd);
    WGPUBindGroupEntry ge = {0};
    ge.buffer = b;
    ge.size = 256;
    WGPUBindGroupDescriptor gd = {0};
    gd.layout = gl;
    gd.entryCount = 1;
    gd.entries = &ge;
    WGPUBindGroup g = wgpuDeviceCreateBindGroup(d, &gd);
    WGPUColorTargetState ct = {0};
    ct.format = WGPUTextureFormat_RGBA8Unorm;
    ct.writeMask = WGPUColorWriteMask_All;
    WGPUFragmentState fs = {0};
    fs.module = m;
    fs.entryPoint = S("fs");
    fs.targetCount = 1;
    fs.targets = &ct;
    WGPURenderPipelineDescriptor rd = WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;
    rd.layout = pl;
    rd.vertex.module = m;
    rd.vertex.entryPoint = S("vs");
    rd.primitive.topology = WGPUPrimitiveTopology_TriangleList;
    rd.multisample.count = 1;
    rd.multisample.mask = ~0u;
    rd.fragment = &fs;
    WGPURenderPipeline rp = wgpuDeviceCreateRenderPipeline(d, &rd);
    WGPURenderPassColorAttachment ca = WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;
    ca.view = tv;
    ca.loadOp = WGPULoadOp_Clear;
    ca.storeOp = WGPUStoreOp_Store;
    WGPURenderPassDescriptor pp = {0};
    pp.colorAttachmentCount = 1;
    pp.colorAttachments = &ca;
    WGPUCommandEncoder e = NULL;
    WGPUCommandBuffer cb = NULL;
#define SEND                                                                                                                                                             \
    wgpuQueueSubmit(q, 1, &cb);                                                                                                                                          \
    wgpuCommandBufferRelease(cb);                                                                                                                                        \
    wgpuCommandEncoderRelease(e);                                                                                                                                        \
    wgpuDevicePoll(d, 1, NULL)
#define DRAWS(N, INSIDE)                                                                                                                                                 \
    {                                                                                                                                                                    \
        e = wgpuDeviceCreateCommandEncoder(d, NULL);                                                                                                                     \
        WGPURenderPassEncoder r = wgpuCommandEncoderBeginRenderPass(e, &pp);                                                                                             \
        wgpuRenderPassEncoderSetPipeline(r, rp);                                                                                                                         \
        uint32_t zero = 0;                                                                                                                                               \
        wgpuRenderPassEncoderSetBindGroup(r, 0, g, 1, &zero);                                                                                                            \
        for (uint32_t k = 0; k < N; k++) {                                                                                                                               \
            INSIDE;                                                                                                                                                      \
        }                                                                                                                                                                \
        wgpuRenderPassEncoderEnd(r);                                                                                                                                     \
        wgpuRenderPassEncoderRelease(r);                                                                                                                                 \
        cb = wgpuCommandEncoderFinish(e, NULL);                                                                                                                          \
    }
    BEST("a draw", "ns", 20000, 12, , DRAWS(20000, wgpuRenderPassEncoderDraw(r, 3, 1, 0, 0)), SEND);
    BEST("a bind group and a draw", "ns", 20000, 12, ,
         DRAWS(20000, uint32_t o = (k & 255) * 256; wgpuRenderPassEncoderSetBindGroup(r, 0, g, 1, &o); wgpuRenderPassEncoderDraw(r, 3, 1, 0, 0)), SEND);
    WGPUBindGroup gs[1000];
    BEST("make a bind group", "ns", 1000, 12, , for (int k = 0; k < 1000; k++) gs[k] = wgpuDeviceCreateBindGroup(d, &gd),
         for (int k = 0; k < 1000; k++) wgpuBindGroupRelease(gs[k]);
         wgpuDevicePoll(d, 1, NULL));
    WGPUBuffer bs[500];
    bd.size = 256;
    BEST("make a buffer", "ns", 500, 12, , for (int k = 0; k < 500; k++) bs[k] = wgpuDeviceCreateBuffer(d, &bd), for (int k = 0; k < 500; k++) wgpuBufferRelease(bs[k]);
         wgpuDevicePoll(d, 1, NULL));
    char data[256] = {0};
    BEST("write 256 bytes to a buffer", "ns", 2000, 12, , for (int k = 0; k < 2000; k++) wgpuQueueWriteBuffer(q, b, (k & 255) * 256, data, 256),
         wgpuQueueSubmit(q, 0, NULL);
         wgpuDevicePoll(d, 1, NULL));
    BEST(
        "encode and submit an empty pass", "ns", 300, 12, ,
        for (int k = 0; k < 300; k++) {
            DRAWS(0, );
            wgpuQueueSubmit(q, 1, &cb);
            wgpuCommandBufferRelease(cb);
            wgpuCommandEncoderRelease(e);
        },
        wgpuDevicePoll(d, 1, NULL));
    if (errors.calls) printf("%s\n", errors.text);
    return errors.calls;
}
