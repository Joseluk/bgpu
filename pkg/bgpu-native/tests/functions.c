// Calls every function of webgpu.h and wgpu.h that needs no window, and checks what it does. `functions [vulkan|dx12|metal|gl]`.
#include "common.h"
#include "layout.h"
#include "../bgpu_atomic.h"
#include "../bgpu_format.h"
#include "../bgpu_metal.h"
#include "../bgpu_options.h"
#include "../bgpu_spirv.h"

_Static_assert(sizeof(BGPUMetalPipelineOptions) == 32 && offsetof(BGPUMetalPipelineOptions, miss) == 24, "Metal pipeline options");
_Static_assert(sizeof(BGPUMetalLibrary) == 24, "Metal library");
_Static_assert(sizeof(BGPUFormatFeatures) == 16, "Format features");

static WGPUInstance I;
static WGPUAdapter A;
static WGPUDevice D;
static WGPUQueue Q;
static Heard ERRORS, LOST;
static int IS_GL;

static void on_scope(WGPUPopErrorScopeStatus s, WGPUErrorType t, WGPUStringView m, void *p, void *q) { UNUSED(q); hear(p, (int)s, m); ((Heard *)p)->kind = (int)t; }
static void on_lost(WGPUDevice const *d, WGPUDeviceLostReason r, WGPUStringView m, void *p, void *q) { UNUSED(q); hear(p, (int)r, m); ((Heard *)p)->made = *d; }
static void on_work(WGPUQueueWorkDoneStatus s, WGPUStringView m, void *p, void *q) { UNUSED(q); hear(p, (int)s, m); }
static void on_log(WGPULogLevel l, WGPUStringView m, void *p) { hear(p, (int)l, m); }
static void on_compute(WGPUCreatePipelineAsyncStatus s, WGPUComputePipeline x, WGPUStringView m, void *p, void *q) { UNUSED(q); hear(p, (int)s, m); ((Heard *)p)->made = x; }
static void on_render(WGPUCreatePipelineAsyncStatus s, WGPURenderPipeline x, WGPUStringView m, void *p, void *q) { UNUSED(q); hear(p, (int)s, m); ((Heard *)p)->made = x; }
static uint64_t LINE, COLUMN, SPAN, MESSAGES;
static void on_info(WGPUCompilationInfoRequestStatus s, WGPUCompilationInfo const *i, void *p, void *q) {
    UNUSED(q);
    MESSAGES = i->messageCount;
    if (i->messageCount) { LINE = i->messages[0].lineNum; COLUMN = i->messages[0].linePos; SPAN = i->messages[0].length; }
    hear(p, (int)s, i->messageCount ? i->messages[0].message : (WGPUStringView){ 0 });
}

// What went wrong between these two, in `h`.
static void watch(void) { wgpuDevicePushErrorScope(D, WGPUErrorFilter_Validation); }
static Heard caught(void) {
    Heard h = { 0 };
    WGPUPopErrorScopeCallbackInfo c = { .mode = WGPUCallbackMode_AllowSpontaneous, .callback = on_scope, .userdata1 = &h };
    wgpuDevicePopErrorScope(D, c);
    CHECK(h.calls == 1 && h.status == WGPUPopErrorScopeStatus_Success);
    return h;
}
#define FAILS(says, ...) do { watch(); __VA_ARGS__; Heard h_ = caught(); CHECK(h_.kind == WGPUErrorType_Validation && strstr(h_.text, says), " but %d: %s", h_.kind, h_.text); } while (0)
#define WORKS(...) do { watch(); __VA_ARGS__; Heard h_ = caught(); CHECK(h_.kind == WGPUErrorType_NoError, " but %s", h_.text); } while (0)

static void names(void) {
    for (size_t i = 0; i < sizeof NAMES / sizeof NAMES[0]; i++) CHECK(wgpuGetProcAddress(S(NAMES[i])) != NULL, " for %s", NAMES[i]);
    WGPUProc p = wgpuGetProcAddress(S("wgpuGetVersion"));
    CHECK(((uint32_t (*)(void))p)() == wgpuGetVersion());
    CHECK(wgpuGetVersion() == 0x1d000101);
    CHECK(wgpuGetProcAddress((WGPUStringView){ "wgpuGetVersionAndMore", 14 }) == p);
    CHECK(wgpuGetProcAddress(S("wgpuGetVersio")) == NULL && wgpuGetProcAddress(S("wgpuGetVersions")) == NULL && wgpuGetProcAddress(S("")) == NULL && wgpuGetProcAddress(S("zzz")) == NULL);
}

static void instances(WGPUBackendType which) {
    WGPUSupportedInstanceFeatures f = { 0 };
    wgpuGetInstanceFeatures(&f);
    CHECK(f.featureCount == 3);
    for (size_t i = 0; i < f.featureCount; i++) CHECK(wgpuHasInstanceFeature(f.features[i]));
    CHECK(!wgpuHasInstanceFeature((WGPUInstanceFeatureName)77));
    wgpuSupportedInstanceFeaturesFreeMembers(f);
    WGPUInstanceLimits l = WGPU_INSTANCE_LIMITS_INIT;
    CHECK(wgpuGetInstanceLimits(&l) == WGPUStatus_Success && l.timedWaitAnyMaxCount >= 64);

    // Without the feature, waiting is an error, and the log says so.
    Heard log = { 0 };
    wgpuSetLogCallback(on_log, &log);
    wgpuSetLogLevel(WGPULogLevel_Error);
    WGPUInstanceExtras x = { .chain = { .sType = (WGPUSType)WGPUSType_InstanceExtras }, .backends = WGPUInstanceBackend_Vulkan, .flags = WGPUInstanceFlag_Default };
    I = wgpuCreateInstance(&(WGPUInstanceDescriptor){ .nextInChain = &x.chain });
    WGPUFutureWaitInfo w = { .future = { 1 } };
    CHECK(wgpuInstanceWaitAny(I, 1, &w, 5) == WGPUWaitStatus_Error);
    CHECK(log.calls == 1 && log.status == WGPULogLevel_Error && strstr(log.text, "TimedWaitAny"), " but %s", log.text);
    wgpuSetLogLevel(WGPULogLevel_Off);
    CHECK(wgpuInstanceWaitAny(I, 1, &w, 5) == WGPUWaitStatus_Error && log.calls == 1);
    CHECK(wgpuInstanceWaitAny(I, 1, &w, 0) == WGPUWaitStatus_Success && w.completed);
    CHECK(wgpuInstanceWaitAny(I, 0, NULL, 0) == WGPUWaitStatus_Success);
    // Only Vulkan was asked for, and there may be none when the tests are for another API.
    size_t n = wgpuInstanceEnumerateAdapters(I, NULL, NULL);
    WGPUAdapter all[32] = { 0 };
    CHECK((n > 0 || which != WGPUBackendType_Vulkan) && n <= 32 && wgpuInstanceEnumerateAdapters(I, NULL, all) == n);
    for (size_t i = 0; i < n; i++) {
        WGPUAdapterInfo v = WGPU_ADAPTER_INFO_INIT;
        CHECK(wgpuAdapterGetInfo(all[i], &v) == WGPUStatus_Success && v.backendType == WGPUBackendType_Vulkan && v.device.length > 0);
        wgpuAdapterInfoFreeMembers(v);
        wgpuAdapterRelease(all[i]);
    }
    WGPUInstanceEnumerateAdapterOptions none = { .backends = WGPUInstanceBackend_Metal };
    CHECK(wgpuInstanceEnumerateAdapters(I, &none, NULL) == 0);
    wgpuInstanceRelease(I);

    WGPUInstanceFeatureName timed = WGPUInstanceFeatureName_TimedWaitAny, wrong = (WGPUInstanceFeatureName)77;
    CHECK(wgpuCreateInstance(&(WGPUInstanceDescriptor){ .requiredFeatureCount = 1, .requiredFeatures = &wrong }) == NULL);
    I = wgpuCreateInstance(&(WGPUInstanceDescriptor){ .requiredFeatureCount = 1, .requiredFeatures = &timed });
    wgpuInstanceAddRef(I);
    wgpuInstanceRelease(I);
    WGPUSupportedWGSLLanguageFeatures g = { 0 };
    wgpuInstanceGetWGSLLanguageFeatures(I, &g);
    CHECK(g.featureCount >= 3);
    for (size_t i = 0; i < g.featureCount; i++) CHECK(wgpuInstanceHasWGSLLanguageFeature(I, g.features[i]));
    CHECK(!wgpuInstanceHasWGSLLanguageFeature(I, (WGPUWGSLLanguageFeatureName)99));
    wgpuSupportedWGSLLanguageFeaturesFreeMembers(g);
    CHECK(wgpuInstanceCreateSurface(I, &(WGPUSurfaceDescriptor){ 0 }) == NULL);
    wgpuSurfaceCapabilitiesFreeMembers((WGPUSurfaceCapabilities){ 0 });

    Heard h = { 0 };
    WGPURequestAdapterOptions o = { .backendType = WGPUBackendType_D3D11 };
    wgpuInstanceRequestAdapter(I, &o, (WGPURequestAdapterCallbackInfo){ .callback = on_adapter, .userdata1 = &h });
    CHECK(h.calls == 1 && h.status != WGPURequestAdapterStatus_Success && !h.made && h.text[0]);
    A = get_adapter(I, which);
    IS_GL = which == WGPUBackendType_OpenGL;
}

static WGPUFeatureName WANTED[] = {
    WGPUFeatureName_TimestampQuery, WGPUFeatureName_IndirectFirstInstance, WGPUFeatureName_TextureComponentSwizzle, WGPUFeatureName_DepthClipControl,
    (WGPUFeatureName)WGPUNativeFeature_Immediates, (WGPUFeatureName)WGPUNativeFeature_MultiDrawIndirectCount, (WGPUFeatureName)WGPUNativeFeature_TextureBindingArray,
    (WGPUFeatureName)WGPUNativeFeature_SampledTextureAndStorageBufferArrayNonUniformIndexing, (WGPUFeatureName)WGPUNativeFeature_PipelineStatisticsQuery,
    (WGPUFeatureName)WGPUNativeFeature_StorageResourceBindingArray, (WGPUFeatureName)WGPUNativeFeature_BufferBindingArray, (WGPUFeatureName)WGPUNativeFeature_AddressModeClampToBorder,
    (WGPUFeatureName)WGPUNativeFeature_AddressModeClampToZero, (WGPUFeatureName)WGPUNativeFeature_PolygonModeLine, (WGPUFeatureName)WGPUNativeFeature_ClearTexture,
    (WGPUFeatureName)WGPUNativeFeature_TimestampQueryInsideEncoders, (WGPUFeatureName)WGPUNativeFeature_TimestampQueryInsidePasses,
    (WGPUFeatureName)WGPUNativeFeature_TextureAtomic, (WGPUFeatureName)WGPUNativeFeature_TextureInt64Atomic, (WGPUFeatureName)WGPUNativeFeature_ShaderInt64,
};
static int has(int f) { return (int)wgpuDeviceHasFeature(D, (WGPUFeatureName)f); }

static void devices(WGPUBackendType which) {
    wgpuAdapterAddRef(A);
    wgpuAdapterRelease(A);
    WGPUSupportedFeatures f = { 0 };
    wgpuAdapterGetFeatures(A, &f);
    CHECK(f.featureCount > 0);
    for (size_t i = 0; i < f.featureCount; i++) CHECK(wgpuAdapterHasFeature(A, f.features[i]));
    CHECK(!wgpuAdapterHasFeature(A, (WGPUFeatureName)0x7000));
    wgpuSupportedFeaturesFreeMembers(f);
    WGPUNativeLimits more = { .chain = { .sType = (WGPUSType)WGPUSType_NativeLimits } };
    WGPULimits most = WGPU_LIMITS_INIT;
    most.nextInChain = &more.chain;
    CHECK(wgpuAdapterGetLimits(A, &most) == WGPUStatus_Success && most.maxTextureDimension2D >= 2048 && more.maxNonSamplerBindings > 0);

    // One that asks for nothing has the defaults, or what the adapter has if that is less.
    Heard h = { 0 };
    wgpuAdapterRequestDevice(A, NULL, (WGPURequestDeviceCallbackInfo){ .callback = on_device, .userdata1 = &h });
    CHECK(h.status == WGPURequestDeviceStatus_Success && h.made);
    WGPULimits l = WGPU_LIMITS_INIT;
    CHECK(wgpuDeviceGetLimits(h.made, &l) == WGPUStatus_Success);
    CHECK(l.maxTextureDimension2D == (most.maxTextureDimension2D < 8192 ? most.maxTextureDimension2D : 8192), " but %u", l.maxTextureDimension2D);
    CHECK(l.maxBindGroups == 4 && l.maxImmediateSize == 0);
    wgpuDeviceRelease(h.made);

    // More than there is.
    WGPULimits much = WGPU_LIMITS_INIT;
    much.maxTextureDimension2D = 1u << 30;
    WGPUDeviceDescriptor d = WGPU_DEVICE_DESCRIPTOR_INIT;
    d.requiredLimits = &much;
    h = (Heard){ 0 };
    wgpuAdapterRequestDevice(A, &d, (WGPURequestDeviceCallbackInfo){ .callback = on_device, .userdata1 = &h });
    CHECK(h.status == WGPURequestDeviceStatus_Error && !h.made && h.text[0]);

    // All that the rest of this uses, if it is there.
    WGPUFeatureName ask[32];
    size_t n = 0;
    for (size_t i = 0; i < sizeof WANTED / sizeof WANTED[0]; i++) if (wgpuAdapterHasFeature(A, WANTED[i])) ask[n++] = WANTED[i];
    d = (WGPUDeviceDescriptor)WGPU_DEVICE_DESCRIPTOR_INIT;
    d.label = S("the device");
    d.defaultQueue.label = S("the queue");
    d.requiredFeatures = ask;
    d.requiredFeatureCount = n;
    d.requiredLimits = &most;
    d.uncapturedErrorCallbackInfo.callback = on_error;
    d.uncapturedErrorCallbackInfo.userdata1 = &ERRORS;
    d.deviceLostCallbackInfo.callback = on_lost;
    d.deviceLostCallbackInfo.userdata1 = &LOST;
    h = (Heard){ 0 };
    wgpuAdapterRequestDevice(A, &d, (WGPURequestDeviceCallbackInfo){ .callback = on_device, .userdata1 = &h });
    CHECK(h.status == WGPURequestDeviceStatus_Success, " but %s", h.text);
    if (!h.made) exit(1);
    D = h.made;
    wgpuDeviceAddRef(D);
    wgpuDeviceRelease(D);
    WGPUNativeLimits got = { .chain = { .sType = (WGPUSType)WGPUSType_NativeLimits } };
    l.nextInChain = &got.chain;
    CHECK(wgpuDeviceGetLimits(D, &l) == WGPUStatus_Success && l.maxTextureDimension2D == most.maxTextureDimension2D && (got.maxNonSamplerBindings == more.maxNonSamplerBindings || more.maxNonSamplerBindings == WGPU_LIMIT_U32_UNDEFINED), " but %u of %u, %u of %u", l.maxTextureDimension2D, most.maxTextureDimension2D, got.maxNonSamplerBindings, more.maxNonSamplerBindings);
    WGPUSupportedFeatures own = { 0 };
    wgpuDeviceGetFeatures(D, &own);
    CHECK(own.featureCount >= n);
    for (size_t i = 0; i < n; i++) CHECK(wgpuDeviceHasFeature(D, ask[i]));
    wgpuSupportedFeaturesFreeMembers(own);
    WGPUAdapterInfo a = WGPU_ADAPTER_INFO_INIT, b = WGPU_ADAPTER_INFO_INIT;
    CHECK(wgpuAdapterGetInfo(A, &a) == WGPUStatus_Success && wgpuDeviceGetAdapterInfo(D, &b) == WGPUStatus_Success);
    CHECK(a.backendType == which && b.backendType == which);
    CHECK(a.deviceID == b.deviceID && a.device.length == b.device.length && !memcmp(a.device.data, b.device.data, a.device.length));
    printf("%.*s, API %d, %zu of %zu features\n", (int)a.device.length, a.device.data, (int)a.backendType, n, sizeof WANTED / sizeof WANTED[0]);
    wgpuAdapterInfoFreeMembers(a);
    wgpuAdapterInfoFreeMembers(b);
    Q = wgpuDeviceGetQueue(D);
    wgpuQueueAddRef(Q);
    wgpuQueueRelease(Q);
    CHECK(wgpuQueueGetTimestampPeriod(Q) > 0);
    CHECK(!wgpuDeviceGetNativeMetalDevice(D) && !wgpuQueueGetNativeMetalCommandQueue(Q));
    wgpuDeviceStartGraphicsDebuggerCapture(D);
    wgpuDeviceStopGraphicsDebuggerCapture(D);
}

static void errors(void) {
    // Without a scope, the callback of the device hears of it.
    WGPUBufferDescriptor b = { .label = S("a bad buffer"), .size = 16, .usage = WGPUBufferUsage_MapRead | WGPUBufferUsage_Storage };
    wgpuBufferRelease(wgpuDeviceCreateBuffer(D, &b));
    CHECK(ERRORS.calls == 1 && ERRORS.kind == WGPUErrorType_Validation && strstr(ERRORS.text, "a bad buffer"));
    FAILS("a bad buffer", wgpuBufferRelease(wgpuDeviceCreateBuffer(D, &b)));
    CHECK(ERRORS.calls == 1);
    // Another kind goes through a scope, and the outer one gets it.
    watch();
    wgpuDevicePushErrorScope(D, WGPUErrorFilter_OutOfMemory);
    wgpuBufferRelease(wgpuDeviceCreateBuffer(D, &b));
    CHECK(caught().kind == WGPUErrorType_NoError);
    CHECK(caught().kind == WGPUErrorType_Validation);
    Heard h = { 0 };
    wgpuDevicePopErrorScope(D, (WGPUPopErrorScopeCallbackInfo){ .callback = on_scope, .userdata1 = &h });
    CHECK(h.calls == 1 && h.status == WGPUPopErrorScopeStatus_Error && h.text[0]);
}

static void buffers(void) {
    uint32_t some[16];
    for (uint32_t i = 0; i < 16; i++) some[i] = i * 3 + 1;
    WGPUBuffer a = new_buffer(D, 64, WGPUBufferUsage_CopySrc | WGPUBufferUsage_CopyDst, some);
    CHECK(wgpuBufferGetSize(a) == 64 && wgpuBufferGetUsage(a) == (WGPUBufferUsage_CopySrc | WGPUBufferUsage_CopyDst) && wgpuBufferGetMapState(a) == WGPUBufferMapState_Unmapped);
    uint32_t out[16] = { 0 };
    read_back(D, Q, a, 0, 64, out);
    CHECK(!memcmp(some, out, 64));
    uint32_t two[2] = { 100, 200 };
    wgpuQueueWriteBuffer(Q, a, 8, two, 8);
    WGPUCommandEncoder e = wgpuDeviceCreateCommandEncoder(D, NULL);
    wgpuCommandEncoderClearBuffer(e, a, 32, WGPU_WHOLE_SIZE);
    submit(D, Q, e);
    read_back(D, Q, a, 0, 64, out);
    CHECK(out[1] == 4 && out[2] == 100 && out[3] == 200 && out[4] == 13 && out[8] == 0 && out[15] == 0);

    // Mapped to write, and then to read, by waiting for its future.
    WGPUBuffer w = new_buffer(D, 64, WGPUBufferUsage_CopySrc | WGPUBufferUsage_MapWrite, NULL), r = new_buffer(D, 64, WGPUBufferUsage_CopyDst | WGPUBufferUsage_MapRead, NULL);
    Heard h = { 0 };
    WGPUBufferMapCallbackInfo c = { .mode = WGPUCallbackMode_WaitAnyOnly, .callback = on_map, .userdata1 = &h };
    WGPUFutureWaitInfo f = { .future = wgpuBufferMapAsync(w, WGPUMapMode_Write, 0, 64, c) };
    CHECK(f.future.id != 0 && !h.calls && wgpuBufferGetMapState(w) == WGPUBufferMapState_Pending);
    CHECK(wgpuInstanceWaitAny(I, 1, &f, UINT64_MAX) == WGPUWaitStatus_Success && f.completed && h.calls == 1 && h.status == WGPUMapAsyncStatus_Success);
    CHECK(wgpuBufferGetMapState(w) == WGPUBufferMapState_Mapped);
    CHECK(wgpuBufferWriteMappedRange(w, 0, some, 32) == WGPUStatus_Success);
    memcpy(wgpuBufferGetMappedRange(w, 32, WGPU_WHOLE_MAP_SIZE), some + 8, 32);
    wgpuBufferUnmap(w);
    e = wgpuDeviceCreateCommandEncoder(D, NULL);
    wgpuCommandEncoderCopyBufferToBuffer(e, w, 0, r, 0, 64);
    submit(D, Q, e);
    h = (Heard){ 0 };
    f.future = wgpuBufferMapAsync(r, WGPUMapMode_Read, 0, 64, c);
    CHECK(wgpuInstanceWaitAny(I, 1, &f, 5000000000ull) == WGPUWaitStatus_Success && h.calls == 1);
    CHECK(!memcmp(wgpuBufferGetConstMappedRange(r, 0, 64), some, 64));
    memset(out, 0, 64);
    CHECK(wgpuBufferReadMappedRange(r, 8, out, 16) == WGPUStatus_Success && !memcmp(out, some + 2, 16));
    void const *p = NULL;
    FAILS("128", p = wgpuBufferGetConstMappedRange(r, 0, 128));
    CHECK(!p);
    wgpuBufferUnmap(r);
    FAILS("not mapped", p = wgpuBufferGetConstMappedRange(r, 0, 64));
    FAILS("not mapped", CHECK(wgpuBufferReadMappedRange(r, 0, out, 16) == WGPUStatus_Error));

    // Taken back before it came, and refused.
    h = (Heard){ 0 };
    c.mode = WGPUCallbackMode_AllowProcessEvents;
    wgpuBufferMapAsync(r, WGPUMapMode_Read, 0, 64, c);
    wgpuBufferUnmap(r);
    for (int i = 0; i < 100 && !h.calls; i++) wgpuInstanceProcessEvents(I);
    CHECK(h.calls == 1 && h.status == WGPUMapAsyncStatus_Aborted, " but %d", h.status);
    h = (Heard){ 0 };
    watch();
    wgpuBufferMapAsync(a, WGPUMapMode_Read, 0, 64, c);
    CHECK(caught().kind == WGPUErrorType_Validation);
    wgpuInstanceProcessEvents(I);
    CHECK(h.calls == 1 && h.status == WGPUMapAsyncStatus_Error && h.text[0], " but %d", h.status);

    wgpuBufferAddRef(a);
    wgpuBufferRelease(a);
    wgpuBufferDestroy(a);
    e = wgpuDeviceCreateCommandEncoder(D, NULL);
    wgpuCommandEncoderClearBuffer(e, a, 0, 64);
    WGPUCommandBuffer cb = wgpuCommandEncoderFinish(e, NULL);
    FAILS("destroyed", wgpuQueueSubmit(Q, 1, &cb));
    wgpuCommandBufferRelease(cb);
    wgpuCommandEncoderRelease(e);
    wgpuBufferRelease(a);
    wgpuBufferRelease(w);
    wgpuBufferRelease(r);
}

static WGPUTexture new_texture(uint32_t w, uint32_t h, WGPUTextureFormat f, WGPUTextureUsage u) {
    WGPUTextureDescriptor d = WGPU_TEXTURE_DESCRIPTOR_INIT;
    d.size = (WGPUExtent3D){ w, h, 1 };
    d.format = f;
    d.usage = u;
    return wgpuDeviceCreateTexture(D, &d);
}
// A recognized format can have no capabilities. Unknown formats instead return an error.
static void unsupported_format(WGPUTextureFormat format) {
    BGPUFormatFeatures f = { UINT64_MAX, UINT32_MAX };
    CHECK(bgpu_native_format_features(A, format, &f) == WGPUStatus_Success);
    CHECK(f.usages == 0 && f.flags == 0, " format %u: usages %llx, flags %x", format, (unsigned long long)f.usages, f.flags);
}

static void formats(WGPUBackendType which) {
    BGPUFormatFeatures f = { 0 };
    CHECK(wgpuGetProcAddress(S("bgpu_native_format_features")) == NULL);
    if (which == WGPUBackendType_D3D12 || which == WGPUBackendType_Metal) {
        if (!wgpuAdapterHasFeature(A, WGPUFeatureName_TextureCompressionETC2)) {
            unsupported_format(WGPUTextureFormat_ETC2RGB8Unorm);
            unsupported_format(WGPUTextureFormat_EACR11Unorm);
        }
        if (!wgpuAdapterHasFeature(A, WGPUFeatureName_TextureCompressionASTC))
            unsupported_format(WGPUTextureFormat_ASTC4x4Unorm);
    }
    CHECK(bgpu_native_format_features(A, WGPUTextureFormat_RGBA8Unorm, &f) == WGPUStatus_Success);
    uint32_t always = BGPUFormat_Filterable | BGPUFormat_MultisampleX4 | BGPUFormat_MultisampleResolve | BGPUFormat_Blendable;
    CHECK((f.usages & WGPUTextureUsage_RenderAttachment) && (f.usages & WGPUTextureUsage_TextureBinding) && (f.flags & always) == always, " but %llx, %x", (unsigned long long)f.usages, f.flags);
    WGPUFeatureName more = (WGPUFeatureName)WGPUNativeFeature_TextureAdapterSpecificFormatFeatures;
    if (wgpuAdapterHasFeature(A, more)) {
        Heard wrongs = { 0 };
        WGPUDevice d = get_device(A, &more, 1, NULL, &wrongs);
        WGPUTextureDescriptor t = WGPU_TEXTURE_DESCRIPTOR_INIT;
        t.size = (WGPUExtent3D){ 8, 8, 1 };
        t.format = WGPUTextureFormat_RGBA8Unorm;
        t.usage = WGPUTextureUsage_RenderAttachment;
        for (uint32_t count = 2, bit = BGPUFormat_MultisampleX2; count <= 16; count *= 2, bit *= 2) {
            int before = wrongs.calls, can = (f.flags & bit) != 0;
            t.sampleCount = count;
            wgpuTextureRelease(wgpuDeviceCreateTexture(d, &t));
            CHECK((wrongs.calls == before) == can, " with %u samples, of flags %x: %s", count, f.flags, wrongs.text);
        }
        // The adapter-specific feature does not enable BC compression on the device.
        if (wgpuAdapterHasFeature(A, WGPUFeatureName_TextureCompressionBC)) {
            t.format = WGPUTextureFormat_BC1RGBAUnorm;
            t.usage = WGPUTextureUsage_TextureBinding;
            t.sampleCount = 1;
            CHECK(bgpu_native_format_features(A, t.format, &f) == WGPUStatus_Success && (f.usages & t.usage));
            int before = wrongs.calls;
            wgpuTextureRelease(wgpuDeviceCreateTexture(d, &t));
            CHECK(wrongs.calls == before + 1 && wrongs.kind == WGPUErrorType_Validation);
            wgpuDeviceRelease(d);
            WGPUFeatureName both[] = { more, WGPUFeatureName_TextureCompressionBC };
            wrongs = (Heard){ 0 };
            d = get_device(A, both, 2, NULL, &wrongs);
            WGPUTexture bc = wgpuDeviceCreateTexture(d, &t);
            CHECK(bc && wrongs.calls == 0, " but %s", wrongs.text);
            wgpuTextureRelease(bc);
        }
        wgpuDeviceRelease(d);
    }
    CHECK(bgpu_native_format_features(A, WGPUTextureFormat_Depth32Float, &f) == WGPUStatus_Success);
    CHECK((f.usages & WGPUTextureUsage_RenderAttachment) && !(f.flags & BGPUFormat_Blendable));
    // Atomics are a flag, and no usage, because webgpu.h has none for them.
    int atomics = wgpuAdapterHasFeature(A, (WGPUFeatureName)WGPUNativeFeature_TextureAtomic);
    CHECK(bgpu_native_format_features(A, WGPUTextureFormat_R32Uint, &f) == WGPUStatus_Success);
    CHECK(!atomics || (f.flags & BGPUFormat_StorageAtomic), " but %x", f.flags);
    CHECK((f.usages & WGPUTextureUsage_StorageBinding) && f.usages >> 6 == 0, " but %llx", (unsigned long long)f.usages);
    CHECK(bgpu_native_format_features(A, (WGPUTextureFormat)0x7000, &f) == WGPUStatus_Error && f.usages == 0 && f.flags == 0);
    CHECK(bgpu_native_format_features(A, WGPUTextureFormat_R32Uint, NULL) == WGPUStatus_Error);
}

static void read_texture(WGPUTexture t, uint32_t w, uint32_t h, uint32_t *to) {
    uint32_t row = (w * 4 + 255) / 256 * 256, *all = malloc(row * h);
    WGPUBuffer b = new_buffer(D, row * h, WGPUBufferUsage_CopyDst | WGPUBufferUsage_CopySrc, NULL);
    WGPUCommandEncoder e = wgpuDeviceCreateCommandEncoder(D, NULL);
    WGPUTexelCopyTextureInfo from = { .texture = t, .aspect = WGPUTextureAspect_All };
    WGPUTexelCopyBufferInfo into = { .buffer = b, .layout = { .bytesPerRow = row, .rowsPerImage = h } };
    WGPUExtent3D size = { w, h, 1 };
    wgpuCommandEncoderCopyTextureToBuffer(e, &from, &into, &size);
    submit(D, Q, e);
    read_back(D, Q, b, 0, row * h, all);
    for (uint32_t y = 0; y < h; y++) memcpy(to + y * w, (char *)all + y * row, w * 4);
    wgpuBufferRelease(b);
    free(all);
}

static void textures(void) {
    WGPUTextureBindingViewDimension as = { .chain = { .sType = WGPUSType_TextureBindingViewDimension }, .textureBindingViewDimension = WGPUTextureViewDimension_2DArray };
    // OpenGL has no views in another format.
    WGPUTextureFormat other = IS_GL ? WGPUTextureFormat_RGBA8Unorm : WGPUTextureFormat_RGBA8UnormSrgb;
    WGPUTextureDescriptor d = WGPU_TEXTURE_DESCRIPTOR_INIT;
    d.nextInChain = &as.chain;
    d.size = (WGPUExtent3D){ 16, 8, 3 };
    d.mipLevelCount = 2;
    d.format = WGPUTextureFormat_RGBA8Unorm;
    d.usage = WGPUTextureUsage_CopySrc | WGPUTextureUsage_CopyDst | WGPUTextureUsage_TextureBinding;
    d.viewFormatCount = !IS_GL;
    d.viewFormats = &other;
    WGPUTexture t = NULL;
    WORKS(t = wgpuDeviceCreateTexture(D, &d));
    CHECK(wgpuTextureGetWidth(t) == 16 && wgpuTextureGetHeight(t) == 8 && wgpuTextureGetDepthOrArrayLayers(t) == 3 && wgpuTextureGetMipLevelCount(t) == 2 && wgpuTextureGetSampleCount(t) == 1);
    CHECK(wgpuTextureGetFormat(t) == WGPUTextureFormat_RGBA8Unorm && wgpuTextureGetDimension(t) == WGPUTextureDimension_2D && wgpuTextureGetUsage(t) == d.usage);
    CHECK(wgpuTextureGetTextureBindingViewDimension(t) == WGPUTextureViewDimension_2DArray);
    CHECK(!wgpuTextureGetNativeMetalTexture(t));
    wgpuTextureAddRef(t);
    wgpuTextureRelease(t);
    WGPUTextureViewDescriptor v = WGPU_TEXTURE_VIEW_DESCRIPTOR_INIT;
    v.format = other;
    v.dimension = WGPUTextureViewDimension_2D;
    v.baseArrayLayer = 1;
    v.arrayLayerCount = 1;
    WGPUTextureView view = NULL;
    WORKS(view = wgpuTextureCreateView(t, &v));
    wgpuTextureViewAddRef(view);
    wgpuTextureViewRelease(view);
    wgpuTextureViewRelease(view);
    v.baseArrayLayer = 7;
    FAILS("", wgpuTextureViewRelease(wgpuTextureCreateView(t, &v)));
    d.format = (WGPUTextureFormat)9999;
    FAILS("9999", CHECK(!wgpuDeviceCreateTexture(D, &d)));
    wgpuTextureDestroy(t);
    wgpuTextureRelease(t);

    // From memory to one, from that to another, from a buffer to part of that, and back.
    WGPUTextureUsage both = WGPUTextureUsage_CopySrc | WGPUTextureUsage_CopyDst | (has(WGPUNativeFeature_ClearTexture) ? WGPUTextureUsage_RenderAttachment : 0);
    WGPUTexture a = new_texture(8, 8, WGPUTextureFormat_RGBA8Unorm, both), b = new_texture(8, 8, WGPUTextureFormat_RGBA8Unorm, both);
    uint32_t in[64], out[64] = { 0 };
    for (uint32_t i = 0; i < 64; i++) in[i] = i * 0x01030507u;
    WGPUTexelCopyTextureInfo ta = { .texture = a, .aspect = WGPUTextureAspect_All }, tb = { .texture = b, .aspect = WGPUTextureAspect_All };
    WGPUTexelCopyBufferLayout l = { .bytesPerRow = 32, .rowsPerImage = 8 };
    WGPUExtent3D all = { 8, 8, 1 }, part = { 4, 2, 1 };
    wgpuQueueWriteTexture(Q, &ta, in, sizeof in, &l, &all);
    uint32_t patch[128] = { 0 };
    for (int i = 0; i < 4; i++) { patch[i] = 0xff000000u + (uint32_t)i; patch[64 + i] = 0xee000000u + (uint32_t)i; }
    WGPUBuffer p = new_buffer(D, sizeof patch, WGPUBufferUsage_CopySrc, patch);
    WGPUCommandEncoder e = wgpuDeviceCreateCommandEncoder(D, NULL);
    wgpuCommandEncoderCopyTextureToTexture(e, &ta, &tb, &all);
    WGPUTexelCopyBufferInfo from = { .buffer = p, .layout = { .bytesPerRow = 256, .rowsPerImage = 2 } };
    tb.origin = (WGPUOrigin3D){ 2, 3, 0 };
    wgpuCommandEncoderCopyBufferToTexture(e, &from, &tb, &part);
    submit(D, Q, e);
    read_texture(b, 8, 8, out);
    CHECK(out[0] == in[0] && out[63] == in[63] && out[3 * 8 + 2] == 0xff000000u && out[3 * 8 + 5] == 0xff000003u && out[4 * 8 + 3] == 0xee000001u && out[3 * 8 + 6] == in[3 * 8 + 6]);
    if (has(WGPUNativeFeature_ClearTexture)) {
        e = wgpuDeviceCreateCommandEncoder(D, NULL);
        wgpuCommandEncoderClearTexture(e, b, NULL);
        WGPUImageSubresourceRange r = { WGPUTextureAspect_All, 0, 1, 0, 1 };
        wgpuCommandEncoderClearTexture(e, a, &r);
        submit(D, Q, e);
        read_texture(b, 8, 8, out);
        CHECK(out[0] == 0 && out[63] == 0 && out[29] == 0);
    }
    wgpuBufferRelease(p);
    wgpuTextureRelease(a);
    wgpuTextureRelease(b);

    WGPUSamplerDescriptor s = WGPU_SAMPLER_DESCRIPTOR_INIT;
    WGPUSampler x = wgpuDeviceCreateSampler(D, &s);
    wgpuSamplerAddRef(x);
    wgpuSamplerRelease(x);
    wgpuSamplerRelease(x);
    WORKS(wgpuSamplerRelease(wgpuDeviceCreateSampler(D, NULL)));
    s.lodMinClamp = -1;
    FAILS("", wgpuSamplerRelease(wgpuDeviceCreateSampler(D, &s)));
}

// Runs a compute pipeline over a buffer, and gives the first word of it.
static uint32_t run(WGPUShaderModule m, const char *entry, WGPUConstantEntry const *constants, size_t n) {
    WGPUComputePipelineDescriptor d = { .compute = { .module = m, .entryPoint = entry ? S(entry) : (WGPUStringView)WGPU_STRING_VIEW_INIT, .constantCount = n, .constants = constants } };
    WGPUComputePipeline p = wgpuDeviceCreateComputePipeline(D, &d);
    WGPUBindGroupLayout l = wgpuComputePipelineGetBindGroupLayout(p, 0);
    WGPUBuffer b = new_buffer(D, 16, WGPUBufferUsage_Storage | WGPUBufferUsage_CopySrc, NULL);
    WGPUBindGroupEntry e = { .buffer = b, .size = WGPU_WHOLE_SIZE };
    WGPUBindGroup g = wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = l, .entryCount = 1, .entries = &e });
    WGPUCommandEncoder c = wgpuDeviceCreateCommandEncoder(D, NULL);
    WGPUComputePassEncoder pass = wgpuCommandEncoderBeginComputePass(c, NULL);
    wgpuComputePassEncoderSetPipeline(pass, p);
    wgpuComputePassEncoderSetBindGroup(pass, 0, g, 0, NULL);
    wgpuComputePassEncoderDispatchWorkgroups(pass, 1, 1, 1);
    // They are the program's no more, and the pass still has them.
    wgpuBindGroupRelease(g);
    wgpuComputePipelineRelease(p);
    wgpuBindGroupLayoutRelease(l);
    wgpuComputePassEncoderEnd(pass);
    wgpuComputePassEncoderRelease(pass);
    submit(D, Q, c);
    uint32_t out[4] = { 0 };
    read_back(D, Q, b, 0, 16, out);
    wgpuBufferRelease(b);
    return out[0];
}

static uint32_t SPIRV[] = { // `v[0] = 7u`, as bnaga writes it.
    0x7230203,0x10000,0x1c,0x12,0x0,0x20011,0x1,0xb000a,0x5f565053,0x5f52484b,0x726f7473,0x5f656761,0x66667562,0x735f7265,0x61726f74,0x635f6567,0x7373616c,0x0,0x6000b,0x1,0x4c534c47,0x6474732e,0x3035342e,0x0,
    0x3000e,0x0,0x1,0x5000f,0x5,0x9,0x6e69616d,0x0,0x60010,0x9,0x11,0x1,0x1,0x1,0x40047,0x4,0x6,0x4,0x40047,0x5,0x22,0x0,0x40047,0x5,0x21,0x0,0x30047,0x6,0x2,0x50048,0x6,0x0,0x23,0x0,0x20013,0x2,0x40015,0x3,0x20,0x0,
    0x3001d,0x4,0x3,0x3001e,0x6,0x4,0x40020,0x7,0xc,0x6,0x4003b,0x7,0x5,0xc,0x30021,0xa,0x2,0x40020,0xb,0xc,0x4,0x4002b,0x3,0xc,0x0,0x4002b,0x3,0xe,0x7,0x40020,0x10,0xc,0x3,0x50036,0x2,0x9,0x0,0xa,0x200f8,0x8,
    0x50041,0xb,0xd,0x5,0xc,0x200f9,0xf,0x200f8,0xf,0x50041,0x10,0x11,0xd,0xc,0x3003e,0x11,0xe,0x100fd,0x10038,
};
static void shaders(void) {
    const char *code = "@group(0) @binding(0) var<storage, read_write> v: array<u32>;\noverride n: u32 = 5u;\n@compute @workgroup_size(1) fn main() { v[0] = n; }\n";
    WGPUShaderModule m = new_shader(D, code);
    wgpuShaderModuleAddRef(m);
    wgpuShaderModuleRelease(m);
    CHECK(run(m, "main", NULL, 0) == 5);
    WGPUConstantEntry c = { .key = S("n"), .value = 41 };
    CHECK(run(m, NULL, &c, 1) == 41);
    Heard h = { 0 };
    WGPUCompilationInfoCallbackInfo i = { .callback = on_info, .userdata1 = &h };
    CHECK(wgpuShaderModuleGetCompilationInfo(m, i).id != 0);
    CHECK(h.calls == 1 && h.status == WGPUCompilationInfoRequestStatus_Success && MESSAGES == 0);
    wgpuShaderModuleRelease(m);

    FAILS("", m = new_shader(D, "fn a() {}\nfn b() { let x = nothing; }\n"));
    h = (Heard){ 0 };
    wgpuShaderModuleGetCompilationInfo(m, i);
    CHECK(MESSAGES == 1 && LINE == 2 && COLUMN == 18 && SPAN == 7 && strstr(h.text, "nothing"), " but %d:%d, %d: %s", (int)LINE, (int)COLUMN, (int)SPAN, h.text);
    wgpuShaderModuleRelease(m);

    WGPUShaderSourceWGSL w = { .chain = { .sType = WGPUSType_ShaderSourceWGSL }, .code = S(code) };
    m = wgpuDeviceCreateShaderModuleTrusted(D, &(WGPUShaderModuleDescriptor){ .nextInChain = &w.chain }, WGPUShaderRuntimeChecks_None);
    CHECK(run(m, "main", NULL, 0) == 5);
    wgpuShaderModuleRelease(m);

    WGPUShaderSourceSPIRV s = { .chain = { .sType = WGPUSType_ShaderSourceSPIRV }, .codeSize = sizeof SPIRV / 4, .code = SPIRV };
    m = wgpuDeviceCreateShaderModule(D, &(WGPUShaderModuleDescriptor){ .nextInChain = &s.chain });
    CHECK(run(m, "main", NULL, 0) == 7);
    wgpuShaderModuleRelease(m);
    m = wgpuDeviceCreateShaderModuleSpirV(D, &(WGPUShaderModuleDescriptorSpirV){ .sourceSize = sizeof SPIRV / 4, .source = SPIRV });
    CHECK(run(m, "main", NULL, 0) == 7);
    wgpuShaderModuleRelease(m);

    WGPUShaderDefine define = { S("VALUE"), S("9u") };
    WGPUShaderSourceGLSL g = { .chain = { .sType = (WGPUSType)WGPUSType_ShaderSourceGLSL }, .stage = WGPUShaderStage_Compute, .defineCount = 1, .defines = &define,
        .code = S("#version 450\nlayout(local_size_x = 1) in;\nlayout(set = 0, binding = 0) buffer B { uint v[]; };\nvoid main() { v[0] = VALUE; }\n") };
    WORKS(m = wgpuDeviceCreateShaderModule(D, &(WGPUShaderModuleDescriptor){ .nextInChain = &g.chain }));
    CHECK(run(m, "main", NULL, 0) == 9);
    wgpuShaderModuleRelease(m);
    FAILS("no source", CHECK(!wgpuDeviceCreateShaderModule(D, &(WGPUShaderModuleDescriptor){ 0 })));
}

static WGPUBindGroupLayout new_layout(WGPUBindGroupLayoutEntry const *e, size_t n) { return wgpuDeviceCreateBindGroupLayout(D, &(WGPUBindGroupLayoutDescriptor){ .entryCount = n, .entries = e }); }
static WGPUPipelineLayout new_pipeline_layout(WGPUBindGroupLayout l, uint32_t immediates) {
    return wgpuDeviceCreatePipelineLayout(D, &(WGPUPipelineLayoutDescriptor){ .bindGroupLayoutCount = 1, .bindGroupLayouts = &l, .immediateSize = immediates });
}

static WGPUTextureDescriptor texel(void) {
    WGPUTextureDescriptor t = WGPU_TEXTURE_DESCRIPTOR_INIT;
    t.size = (WGPUExtent3D){ 1, 1, 1 };
    t.usage = WGPUTextureUsage_StorageBinding | WGPUTextureUsage_CopyDst | WGPUTextureUsage_CopySrc;
    return t;
}
// 64 invocations of the shader change one texel, and count themselves in a buffer beside it. What the texel has in the end is given.
static uint64_t together(BGPUAtomicFormat format, WGPUTextureFormat known, const char *code) {
    WGPUTextureDescriptor t = texel();
    WGPUTexture x = bgpu_native_atomic_texture(D, &t, format);
    CHECK(wgpuTextureGetFormat(x) == known && wgpuTextureGetUsage(x) == t.usage);
    WGPUTextureView v = wgpuTextureCreateView(x, NULL);
    WGPUBindGroupLayoutEntry e = { .binding = 1, .visibility = WGPUShaderStage_Compute, .buffer = { .type = WGPUBufferBindingType_Storage } };
    BGPUAtomicLayout a = { .binding = 0, .format = format, .visibility = WGPUShaderStage_Compute };
    WGPUBindGroupLayout l = bgpu_native_atomic_bind_group_layout(D, &(WGPUBindGroupLayoutDescriptor){ .entryCount = 1, .entries = &e }, 1, &a);
    WGPUPipelineLayout pl = new_pipeline_layout(l, 0);
    WGPUShaderModule m = new_shader(D, code);
    WGPUComputePipeline p = wgpuDeviceCreateComputePipeline(D, &(WGPUComputePipelineDescriptor){ .layout = pl, .compute = { .module = m, .entryPoint = S("main") } });
    WGPUBuffer count = new_buffer(D, 4, WGPUBufferUsage_Storage | WGPUBufferUsage_CopySrc, NULL), b = new_buffer(D, 256, WGPUBufferUsage_CopyDst | WGPUBufferUsage_CopySrc, NULL);
    WGPUBindGroupEntry has_both[] = { { .binding = 0, .textureView = v }, { .binding = 1, .buffer = count, .size = WGPU_WHOLE_SIZE } };
    WGPUBindGroup g = wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = l, .entryCount = 2, .entries = has_both });
    WGPUCommandEncoder c = wgpuDeviceCreateCommandEncoder(D, NULL);
    WGPUComputePassEncoder pass = wgpuCommandEncoderBeginComputePass(c, NULL);
    wgpuComputePassEncoderSetPipeline(pass, p);
    wgpuComputePassEncoderSetBindGroup(pass, 0, g, 0, NULL);
    wgpuComputePassEncoderDispatchWorkgroups(pass, 1, 1, 1);
    wgpuComputePassEncoderEnd(pass);
    wgpuComputePassEncoderRelease(pass);
    WGPUTexelCopyBufferInfo into = { .buffer = b, .layout = { .bytesPerRow = 256, .rowsPerImage = 1 } };
    wgpuCommandEncoderCopyTextureToBuffer(c, &(WGPUTexelCopyTextureInfo){ .texture = x, .aspect = WGPUTextureAspect_All }, &into, &t.size);
    submit(D, Q, c);
    uint32_t counted = 0;
    read_back(D, Q, count, 0, 4, &counted);
    CHECK(counted == 64, " but %u", counted);
    uint64_t out = 0;
    read_back(D, Q, b, 0, format == BGPUAtomicFormat_R64Uint ? 8 : 4, &out);
    wgpuBufferRelease(b);
    wgpuBufferRelease(count);
    wgpuBindGroupRelease(g);
    wgpuComputePipelineRelease(p);
    wgpuShaderModuleRelease(m);
    wgpuPipelineLayoutRelease(pl);
    wgpuBindGroupLayoutRelease(l);
    wgpuTextureViewRelease(v);
    wgpuTextureRelease(x);
    return out;
}
#define ATOMIC(format, body) "@group(0) @binding(0) var t: texture_storage_2d<" format ", atomic>;\n@group(0) @binding(1) var<storage, read_write> n: atomic<u32>;\n" \
    "@compute @workgroup_size(64) fn main(@builtin(local_invocation_index) i: u32) { atomicAdd(&n, 1u); " body " }\n"
static void atomics(void) {
    int one = has(WGPUNativeFeature_TextureAtomic), two = one && has(WGPUNativeFeature_TextureInt64Atomic);
    CHECK((bgpu_native_atomic_has_format(A, BGPUAtomicFormat_R32Uint) != 0) == one && (bgpu_native_atomic_has_format(A, BGPUAtomicFormat_R32Sint) != 0) == one);
    CHECK((bgpu_native_atomic_has_format(A, BGPUAtomicFormat_R64Uint) != 0) == two);
    CHECK(!bgpu_native_atomic_has_format(A, 0) && !bgpu_native_atomic_has_format(A, 4) && !bgpu_native_atomic_has_format(A, WGPUTextureFormat_R32Uint));
    CHECK(!wgpuGetProcAddress(S("bgpu_native_atomic_has_format")) && !wgpuGetProcAddress(S("bgpu_native_atomic_texture")) && !wgpuGetProcAddress(S("bgpu_native_atomic_bind_group_layout")));

    // The bit that bgpu has for them is none of webgpu.h, with or without the feature.
    WGPUTextureDescriptor t = texel();
    t.format = WGPUTextureFormat_R32Uint;
    t.usage |= 0x10000;
    FAILS("unknown texture usage", CHECK(!wgpuDeviceCreateTexture(D, &t)));
    t.usage = WGPUTextureUsage_StorageBinding;
    WGPUTexture x = wgpuDeviceCreateTexture(D, &t);
    FAILS("unknown texture usage", CHECK(!wgpuTextureCreateView(x, &(WGPUTextureViewDescriptor){ .mipLevelCount = 1, .arrayLayerCount = 1, .usage = 0x10008 })));
    wgpuTextureRelease(x);
    if (!one) return;

    t = texel();
    BGPUAtomicLayout a = { .format = BGPUAtomicFormat_R32Uint, .visibility = WGPUShaderStage_Compute };
    WGPUBindGroupLayoutDescriptor none = { 0 };
    FAILS("missing", CHECK(!bgpu_native_atomic_texture(D, NULL, BGPUAtomicFormat_R32Uint)));
    FAILS("no format 0", CHECK(!bgpu_native_atomic_texture(D, &t, 0)));
    FAILS("no format 4", CHECK(!bgpu_native_atomic_texture(D, &t, 4)));
    t.format = WGPUTextureFormat_R32Uint;
    FAILS("format of its own", CHECK(!bgpu_native_atomic_texture(D, &t, BGPUAtomicFormat_R32Uint)));
    t = texel();
    t.usage = WGPUTextureUsage_CopySrc;
    FAILS("StorageBinding", CHECK(!bgpu_native_atomic_texture(D, &t, BGPUAtomicFormat_R32Uint)));
    FAILS("missing", CHECK(!bgpu_native_atomic_bind_group_layout(D, NULL, 1, &a)));
    FAILS("missing", CHECK(!bgpu_native_atomic_bind_group_layout(D, &none, 1, NULL)));
    FAILS("missing", CHECK(!bgpu_native_atomic_bind_group_layout(D, &(WGPUBindGroupLayoutDescriptor){ .entryCount = 1 }, 1, &a)));
    a.format = 4;
    FAILS("no format 4", CHECK(!bgpu_native_atomic_bind_group_layout(D, &none, 1, &a)));
    a.format = BGPUAtomicFormat_R32Uint;
    a.visibility = 0x40;
    FAILS("visibility", CHECK(!bgpu_native_atomic_bind_group_layout(D, &none, 1, &a)));
    a.visibility = WGPUShaderStage_Compute;
    a.viewDimension = (WGPUTextureViewDimension)7;
    FAILS("view dimension", CHECK(!bgpu_native_atomic_bind_group_layout(D, &none, 1, &a)));

    // Ordinary storage is insufficient. Explicit storage views of atomic textures still work.
    a.viewDimension = WGPUTextureViewDimension_2D;
    WGPUBindGroupLayout l = bgpu_native_atomic_bind_group_layout(D, &none, 1, &a);
    WGPUBindGroupEntry e = { 0 };
    WGPUBindGroupDescriptor group = { .layout = l, .entryCount = 1, .entries = &e };
    WGPUBindGroup g = NULL;
    t = texel();
    t.format = WGPUTextureFormat_R32Uint;
    x = wgpuDeviceCreateTexture(D, &t);
    e.textureView = wgpuTextureCreateView(x, NULL);
    FAILS("STORAGE_ATOMIC", g = wgpuDeviceCreateBindGroup(D, &group));
    if (g) wgpuBindGroupRelease(g);
    // The same ordinary view is valid for non-atomic storage.
    WGPUBindGroupLayoutEntry storage = { .visibility = WGPUShaderStage_Compute,
        .storageTexture = { .access = WGPUStorageTextureAccess_WriteOnly, .format = t.format, .viewDimension = WGPUTextureViewDimension_2D } };
    group.layout = wgpuDeviceCreateBindGroupLayout(D, &(WGPUBindGroupLayoutDescriptor){ .entryCount = 1, .entries = &storage });
    WORKS(g = wgpuDeviceCreateBindGroup(D, &group));
    CHECK(g);
    if (g) wgpuBindGroupRelease(g);
    wgpuBindGroupLayoutRelease(group.layout);
    group.layout = l;
    wgpuTextureViewRelease(e.textureView);
    wgpuTextureRelease(x);
    t = texel();
    x = bgpu_native_atomic_texture(D, &t, a.format);
    WGPUTextureViewDescriptor view = WGPU_TEXTURE_VIEW_DESCRIPTOR_INIT;
    view.usage = WGPUTextureUsage_StorageBinding;
    e.textureView = wgpuTextureCreateView(x, &view);
    WORKS(g = wgpuDeviceCreateBindGroup(D, &group));
    CHECK(g);
    if (g) wgpuBindGroupRelease(g);
    wgpuTextureViewRelease(e.textureView);
    wgpuTextureRelease(x);
    wgpuBindGroupLayoutRelease(l);

    uint64_t got = 0;
    WORKS(got = together(BGPUAtomicFormat_R32Uint, WGPUTextureFormat_R32Uint, ATOMIC("r32uint", "textureAtomicMax(t, vec2i(0), (i * 37u) % 64u + 1000u);")));
    CHECK(got == 1063, " but %llu", (unsigned long long)got);
    WORKS(got = together(BGPUAtomicFormat_R32Sint, WGPUTextureFormat_R32Sint, ATOMIC("r32sint", "textureAtomicMin(t, vec2i(0), -i32((i * 37u) % 64u) - 1000i);")));
    CHECK((int32_t)got == -1063, " but %d", (int32_t)got);
    if (!two || !has(WGPUNativeFeature_ShaderInt64)) return;
    WORKS(got = together(BGPUAtomicFormat_R64Uint, WGPUTextureFormat_Undefined, ATOMIC("r64uint", "textureAtomicMax(t, vec2i(0), (u64((i * 37u) % 64u) << 32u) + 5lu);")));
    CHECK(got == (63ull << 32) + 5, " but %llu", (unsigned long long)got);
}

// A device that did not ask for the feature can use none of it.
static void no_atomics(void) {
    Heard wrongs = { 0 };
    WGPUDevice plain = get_device(A, NULL, 0, NULL, &wrongs);
    WGPUTextureDescriptor t = texel();
    BGPUAtomicLayout a = { .format = BGPUAtomicFormat_R32Uint, .visibility = WGPUShaderStage_Compute };
    WGPUBindGroupLayoutDescriptor none = { 0 };
    CHECK(!bgpu_native_atomic_texture(plain, &t, BGPUAtomicFormat_R32Uint) && wrongs.calls == 1 && strstr(wrongs.text, "TextureAtomic"), " but %s", wrongs.text);
    WGPUBindGroupLayout l = bgpu_native_atomic_bind_group_layout(plain, &none, 1, &a);
    CHECK(wrongs.calls == 2 && wrongs.kind == WGPUErrorType_Validation, " but %d, %s", wrongs.calls, wrongs.text);
    if (l) wgpuBindGroupLayoutRelease(l);
    wgpuDeviceRelease(plain);
    if (!bgpu_native_atomic_has_format(A, BGPUAtomicFormat_R64Uint)) return;
    // 64 bits need a feature more.
    WGPUFeatureName narrow = (WGPUFeatureName)WGPUNativeFeature_TextureAtomic;
    wrongs = (Heard){ 0 };
    plain = get_device(A, &narrow, 1, NULL, &wrongs);
    WGPUTexture x = bgpu_native_atomic_texture(plain, &t, BGPUAtomicFormat_R32Uint);
    CHECK(x && wrongs.calls == 0, " but %s", wrongs.text);
    if (x) wgpuTextureRelease(x);
    CHECK(!bgpu_native_atomic_texture(plain, &t, BGPUAtomicFormat_R64Uint) && wrongs.calls == 1 && strstr(wrongs.text, "TextureInt64Atomic"), " but %s", wrongs.text);
    wgpuDeviceRelease(plain);
}

// SPIR-V that the driver gets as it is.
static void trusted(void) {
    WGPUShaderModuleDescriptorSpirV s = { .label = S("trusted"), .sourceSize = sizeof SPIRV / 4, .source = SPIRV };
    WGPUAdapterInfo info = WGPU_ADAPTER_INFO_INIT;
    wgpuAdapterGetInfo(A, &info);
    int is_vulkan = info.backendType == WGPUBackendType_Vulkan;
    wgpuAdapterInfoFreeMembers(info);
    CHECK(!wgpuGetProcAddress(S("bgpu_native_spirv_trusted_module")));
    FAILS(is_vulkan ? "BGPUDeviceOption_TrustedSpirV" : "needs a Vulkan device", CHECK(!bgpu_native_spirv_trusted_module(D, &s)));

    // With all other options that the adapter has.
    BGPUDeviceOption options[] = { BGPUDeviceOption_TrustedSpirV, BGPUDeviceOption_LowMemory, BGPUDeviceOption_MeshShader };
    size_t count = bgpu_native_has_option(A, BGPUDeviceOption_MeshShader) ? 3 : 2;
    CHECK((bgpu_native_has_option(A, BGPUDeviceOption_TrustedSpirV) != 0) == is_vulkan);
    Heard h = { 0 }, wrongs = { 0 };
    WGPUDeviceDescriptor d = WGPU_DEVICE_DESCRIPTOR_INIT;
    d.uncapturedErrorCallbackInfo.callback = on_error;
    d.uncapturedErrorCallbackInfo.userdata1 = &wrongs;
    bgpu_native_request_device(A, &d, count, options, (WGPURequestDeviceCallbackInfo){ .callback = on_device, .userdata1 = &h });
    if (!is_vulkan) { CHECK(h.calls == 1 && h.status == WGPURequestDeviceStatus_Error && !h.made && strstr(h.text, "Vulkan"), " but %s", h.text); return; }
    CHECK(h.status == WGPURequestDeviceStatus_Success && h.made, " but %s", h.text);
    if (!h.made) return;
    WGPUDevice was = D;
    WGPUQueue q = Q;
    D = h.made;
    Q = wgpuDeviceGetQueue(D);

    // The same shader, with an `OpNop` after an `OpLabel`, where bnaga does not read one. The ordinary function still refuses it, and takes the other one.
    enum { N = sizeof SPIRV / 4 };
    uint32_t words[N + 1];
    size_t n = 0;
    for (size_t i = 0; i < N; i++) {
        words[n++] = SPIRV[i];
        if (i && SPIRV[i - 1] == 0x200f8 && SPIRV[i] == 0xf) words[n++] = 0x10000;
    }
    CHECK(n == N + 1);
    s.sourceSize = (uint32_t)n;
    s.source = words;
    WGPUShaderModule m = NULL;
    FAILS("", m = wgpuDeviceCreateShaderModuleSpirV(D, &s));
    wgpuShaderModuleRelease(m);
    WGPUShaderModuleDescriptorSpirV ordinary = { .sourceSize = N, .source = SPIRV };
    WORKS(m = wgpuDeviceCreateShaderModuleSpirV(D, &ordinary));
    CHECK(run(m, "main", NULL, 0) == 7);
    wgpuShaderModuleRelease(m);

    WORKS(m = bgpu_native_spirv_trusted_module(D, &s));
    WGPUBindGroupLayout l = new_layout(&(WGPUBindGroupLayoutEntry){ .visibility = WGPUShaderStage_Compute, .buffer = { .type = WGPUBufferBindingType_Storage } }, 1);
    WGPUPipelineLayout pl = new_pipeline_layout(l, 0);
    WGPUComputePipelineDescriptor made_of = { .layout = pl, .compute = { .module = m, .entryPoint = S("main") } };
    WGPUComputePipeline p = NULL;
    WORKS(p = wgpuDeviceCreateComputePipeline(D, &made_of));
    WGPUBuffer b = new_buffer(D, 16, WGPUBufferUsage_Storage | WGPUBufferUsage_CopySrc, NULL);
    WGPUBindGroup g = wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = l, .entryCount = 1, .entries = &(WGPUBindGroupEntry){ .buffer = b, .size = 16 } });
    WGPUCommandEncoder c = wgpuDeviceCreateCommandEncoder(D, NULL);
    WGPUComputePassEncoder pass = wgpuCommandEncoderBeginComputePass(c, NULL);
    wgpuComputePassEncoderSetPipeline(pass, p);
    wgpuComputePassEncoderSetBindGroup(pass, 0, g, 0, NULL);
    wgpuComputePassEncoderDispatchWorkgroups(pass, 1, 1, 1);
    wgpuComputePassEncoderEnd(pass);
    wgpuComputePassEncoderRelease(pass);
    submit(D, Q, c);
    uint32_t out = 0;
    read_back(D, Q, b, 0, 4, &out);
    CHECK(out == 7, " but %u", out);
    wgpuBindGroupRelease(g);
    wgpuBufferRelease(b);
    wgpuComputePipelineRelease(p);
    made_of.compute.entryPoint = (WGPUStringView)WGPU_STRING_VIEW_INIT;
    WORKS(p = wgpuDeviceCreateComputePipeline(D, &made_of));
    wgpuComputePipelineRelease(p);

    // With a constant, without a layout, or with an entry point that is not there.
    made_of.compute.constantCount = 1;
    made_of.compute.constants = &(WGPUConstantEntry){ .key = S("0"), .value = 1 };
    FAILS("no constants", p = wgpuDeviceCreateComputePipeline(D, &made_of));
    if (p) wgpuComputePipelineRelease(p);
    made_of.compute.constantCount = 0;
    made_of.layout = NULL;
    FAILS("implicit", p = wgpuDeviceCreateComputePipeline(D, &made_of));
    if (p) wgpuComputePipelineRelease(p);
    made_of.layout = pl;
    made_of.compute.entryPoint = S("nothing");
    FAILS("nothing", p = wgpuDeviceCreateComputePipeline(D, &made_of));
    if (p) wgpuComputePipelineRelease(p);
    wgpuPipelineLayoutRelease(pl);
    wgpuBindGroupLayoutRelease(l);
    wgpuShaderModuleRelease(m);

    // Words that are broken where the names of the entry points are looked for.
    FAILS("missing", CHECK(!bgpu_native_spirv_trusted_module(D, NULL)));
    FAILS("missing", CHECK(!bgpu_native_spirv_trusted_module(D, &(WGPUShaderModuleDescriptorSpirV){ .sourceSize = 5 })));
    s.sourceSize = 4;
    FAILS("not SPIR-V", CHECK(!bgpu_native_spirv_trusted_module(D, &s)));
    s.sourceSize = (uint32_t)n - 1;
    words[n - 2] = 0x20038;
    FAILS("broken length", CHECK(!bgpu_native_spirv_trusted_module(D, &s)));
    s.sourceSize = (uint32_t)n;
    words[n - 2] = 0x38;
    FAILS("broken length", CHECK(!bgpu_native_spirv_trusted_module(D, &s)));
    words[n - 2] = 0x100fd;
    size_t name = 0;
    while (words[name] != 0x6e69616d) name++;
    words[name + 1] = 0x6e69616d;
    FAILS("does not end", CHECK(!bgpu_native_spirv_trusted_module(D, &s)));
    words[4] = 1;
    FAILS("header", CHECK(!bgpu_native_spirv_trusted_module(D, &s)));
    words[0] = 0x03022307;
    FAILS("not SPIR-V", CHECK(!bgpu_native_spirv_trusted_module(D, &s)));
    CHECK(wrongs.calls == 0, " but %s", wrongs.text);
    wgpuQueueRelease(Q);
    wgpuDeviceRelease(D);
    D = was;
    Q = q;
}

static void compute(void) {
    int immediates = has(WGPUNativeFeature_Immediates), stats = has(WGPUNativeFeature_PipelineStatisticsQuery), stamps = has(WGPUFeatureName_TimestampQuery), inside = has(WGPUNativeFeature_TimestampQueryInsidePasses);
    WGPUBindGroupLayoutEntry e = WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT;
    e.visibility = WGPUShaderStage_Compute;
    e.buffer.type = WGPUBufferBindingType_Storage;
    e.buffer.hasDynamicOffset = 1;
    WGPUBindGroupLayout l = new_layout(&e, 1);
    wgpuBindGroupLayoutAddRef(l);
    wgpuBindGroupLayoutRelease(l);
    WGPUPipelineLayout pl = new_pipeline_layout(l, immediates ? 8 : 0);
    wgpuPipelineLayoutAddRef(pl);
    wgpuPipelineLayoutRelease(pl);
    WGPUShaderModule m = new_shader(D, immediates
        ? "struct P { a: u32, b: u32 }\nvar<immediate> p: P;\n@group(0) @binding(0) var<storage, read_write> v: array<atomic<u32>, 4>;\n@compute @workgroup_size(4) fn main() { atomicAdd(&v[0], p.a); atomicAdd(&v[1], p.b); }\n"
        : "@group(0) @binding(0) var<storage, read_write> v: array<atomic<u32>, 4>;\n@compute @workgroup_size(4) fn main() { atomicAdd(&v[0], 2u); atomicAdd(&v[1], 30u); }\n");
    WGPUComputePipelineDescriptor d = { .label = S("adds"), .layout = pl, .compute = { .module = m, .entryPoint = S("main") } };
    Heard h = { 0 };
    CHECK(wgpuDeviceCreateComputePipelineAsync(D, &d, (WGPUCreateComputePipelineAsyncCallbackInfo){ .callback = on_compute, .userdata1 = &h }).id != 0);
    CHECK(h.calls == 1 && h.status == WGPUCreatePipelineAsyncStatus_Success && h.made, " but %s", h.text);
    WGPUComputePipeline p = h.made;
    wgpuComputePipelineAddRef(p);
    wgpuComputePipelineRelease(p);
    int before = ERRORS.calls;
    d.compute.entryPoint = S("nowhere");
    h = (Heard){ 0 };
    wgpuDeviceCreateComputePipelineAsync(D, &d, (WGPUCreateComputePipelineAsyncCallbackInfo){ .callback = on_compute, .userdata1 = &h });
    CHECK(h.calls == 1 && h.status == WGPUCreatePipelineAsyncStatus_ValidationError && !h.made && h.text[0] && ERRORS.calls == before);

    WGPUBuffer b = new_buffer(D, 1024, WGPUBufferUsage_Storage | WGPUBufferUsage_CopySrc, NULL), results = new_buffer(D, 1024, WGPUBufferUsage_QueryResolve | WGPUBufferUsage_CopySrc, NULL);
    uint32_t args[4] = { 0, 3, 1, 1 };
    WGPUBuffer indirect = new_buffer(D, 16, WGPUBufferUsage_Indirect, args);
    WGPUBindGroupEntry ge = { .buffer = b, .size = 16 };
    WGPUBindGroup g = wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = l, .entryCount = 1, .entries = &ge });
    wgpuBindGroupAddRef(g);
    wgpuBindGroupRelease(g);
    WGPUQuerySet times = NULL, counts = NULL;
    if (stamps) {
        times = wgpuDeviceCreateQuerySet(D, &(WGPUQuerySetDescriptor){ .type = WGPUQueryType_Timestamp, .count = 4 });
        CHECK(wgpuQuerySetGetCount(times) == 4 && wgpuQuerySetGetType(times) == WGPUQueryType_Timestamp);
    }
    if (stats) {
        WGPUPipelineStatisticName which = WGPUPipelineStatisticName_ComputeShaderInvocations;
        WGPUQuerySetDescriptorExtras x = { .chain = { .sType = (WGPUSType)WGPUSType_QuerySetDescriptorExtras }, .pipelineStatistics = &which, .pipelineStatisticCount = 1 };
        WORKS(counts = wgpuDeviceCreateQuerySet(D, &(WGPUQuerySetDescriptor){ .nextInChain = &x.chain, .type = (WGPUQueryType)WGPUNativeQueryType_PipelineStatistics, .count = 1 }));
        CHECK(wgpuQuerySetGetType(counts) == (WGPUQueryType)WGPUNativeQueryType_PipelineStatistics);
    }
    WGPUCommandEncoder c = wgpuDeviceCreateCommandEncoder(D, &(WGPUCommandEncoderDescriptor){ .label = S("computes") });
    wgpuCommandEncoderAddRef(c);
    wgpuCommandEncoderRelease(c);
    wgpuCommandEncoderPushDebugGroup(c, S("all"));
    wgpuCommandEncoderInsertDebugMarker(c, S("here"));
    WGPUPassTimestampWrites tw = { .querySet = times, .beginningOfPassWriteIndex = 0, .endOfPassWriteIndex = 1 };
    WGPUComputePassEncoder s = wgpuCommandEncoderBeginComputePass(c, &(WGPUComputePassDescriptor){ .label = S("adds"), .timestampWrites = stamps ? &tw : NULL });
    wgpuComputePassEncoderAddRef(s);
    wgpuComputePassEncoderRelease(s);
    wgpuComputePassEncoderSetLabel(s, S("adds more"));
    wgpuComputePassEncoderPushDebugGroup(s, S("inside"));
    wgpuComputePassEncoderInsertDebugMarker(s, S("there"));
    if (stats) wgpuComputePassEncoderBeginPipelineStatisticsQuery(s, counts, 0);
    wgpuComputePassEncoderSetPipeline(s, p);
    uint32_t offset = 256;
    wgpuComputePassEncoderSetBindGroup(s, 0, g, 1, &offset);
    uint32_t add[2] = { 2, 30 };
    if (immediates) wgpuComputePassEncoderSetImmediates(s, 0, add, 8);
    for (int i = 0; i < 300; i++) wgpuComputePassEncoderDispatchWorkgroups(s, 1, 1, 1); // More steps than there is room for.
    wgpuComputePassEncoderDispatchWorkgroupsIndirect(s, indirect, 4);
    if (stats) wgpuComputePassEncoderEndPipelineStatisticsQuery(s);
    if (inside) wgpuComputePassEncoderWriteTimestamp(s, times, 2);
    wgpuComputePassEncoderPopDebugGroup(s);
    wgpuComputePassEncoderEnd(s);
    FAILS("ended", wgpuComputePassEncoderEnd(s));
    FAILS("ended", wgpuComputePassEncoderDispatchWorkgroups(s, 1, 1, 1));
    FAILS("ended", wgpuComputePassEncoderInsertDebugMarker(s, S("late")));
    wgpuComputePassEncoderRelease(s);
    if (has(WGPUNativeFeature_TimestampQueryInsideEncoders)) wgpuCommandEncoderWriteTimestamp(c, times, 3);
    if (stamps) wgpuCommandEncoderResolveQuerySet(c, times, 0, 2, results, 0);
    if (stats) wgpuCommandEncoderResolveQuerySet(c, counts, 0, 1, results, 256);
    wgpuCommandEncoderPopDebugGroup(c);
    WGPUCommandBuffer cb = NULL;
    WORKS(cb = wgpuCommandEncoderFinish(c, &(WGPUCommandBufferDescriptor){ .label = S("commands") }));
    FAILS("ended", CHECK(!wgpuCommandEncoderFinish(c, NULL)));
    FAILS("ended", wgpuCommandEncoderInsertDebugMarker(c, S("late")));
    wgpuCommandEncoderRelease(c);
    wgpuCommandBufferAddRef(cb);
    wgpuCommandBufferRelease(cb);
    wgpuCommandBufferSetLabel(cb, S("the commands"));
    WGPUSubmissionIndex index = 0;
    WORKS(index = wgpuQueueSubmitForIndex(Q, 1, &cb));
    CHECK(index > 0);
    wgpuCommandBufferRelease(cb);
    h = (Heard){ 0 };
    Heard h2 = { 0 };
    WGPUFutureWaitInfo f[2] = { { .future = { 1 } }, { .future = wgpuQueueOnSubmittedWorkDone(Q, (WGPUQueueWorkDoneCallbackInfo){ .mode = WGPUCallbackMode_AllowProcessEvents, .callback = on_work, .userdata1 = &h }) } };
    WGPUFuture second = wgpuQueueOnSubmittedWorkDone(Q, (WGPUQueueWorkDoneCallbackInfo){ .mode = WGPUCallbackMode_AllowProcessEvents, .callback = on_work, .userdata1 = &h2 });
    CHECK(second.id != f[1].future.id);
    CHECK(wgpuInstanceWaitAny(I, 1, f + 1, UINT64_MAX) == WGPUWaitStatus_Success && f[1].completed && h.calls == 1 && h.status == WGPUQueueWorkDoneStatus_Success && !h2.calls);
    CHECK(wgpuDevicePoll(D, 1, &index) && h2.calls == 1 && h.calls == 1);
    uint32_t out[4] = { 0 };
    read_back(D, Q, b, 256, 16, out);
    CHECK(out[0] == 303 * 4 * 2 && out[1] == 303 * 4 * 30, " but %u and %u", out[0], out[1]);
    uint64_t q[2] = { 0 };
    if (stamps) { read_back(D, Q, results, 0, 16, q); CHECK(q[1] >= q[0] && q[1] != 0); }
    // The indirect dispatch may be checked first, by a shader that is counted too.
    if (stats) { read_back(D, Q, results, 256, 16, q); CHECK(q[0] >= 303 * 4 && q[0] <= 303 * 4 + 1, " but %d", (int)q[0]); }
    if (times) { wgpuQuerySetAddRef(times); wgpuQuerySetRelease(times); wgpuQuerySetDestroy(times); wgpuQuerySetRelease(times); }
    if (counts) wgpuQuerySetRelease(counts);
    FAILS("query type", CHECK(!wgpuDeviceCreateQuerySet(D, &(WGPUQuerySetDescriptor){ .type = (WGPUQueryType)99, .count = 1 })));

    // What is at a binding has to be something.
    WGPUBindGroupLayoutEntry none = WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT;
    none.visibility = WGPUShaderStage_Compute;
    FAILS("no kind", CHECK(!new_layout(&none, 1)));
    WGPUBindGroupEntry nothing = { 0 };
    FAILS("nothing for binding", CHECK(!wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = l, .entryCount = 1, .entries = &nothing })));

    // Arrays of buffers.
    if (has(WGPUNativeFeature_BufferBindingArray) && has(WGPUNativeFeature_StorageResourceBindingArray)) {
        WGPUBindGroupLayoutEntryExtras lx = { .chain = { .sType = (WGPUSType)WGPUSType_BindGroupLayoutEntryExtras }, .count = 3 };
        WGPUBindGroupLayoutEntry le[2] = { WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT, WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT };
        le[0].nextInChain = &lx.chain;
        le[0].visibility = le[1].visibility = WGPUShaderStage_Compute;
        le[0].buffer.type = WGPUBufferBindingType_ReadOnlyStorage;
        le[1].binding = 1;
        le[1].buffer.type = WGPUBufferBindingType_Storage;
        WGPUBindGroupLayout al = NULL;
        WORKS(al = new_layout(le, 2));
        uint32_t values[3][4] = { { 5 }, { 70 }, { 900 } };
        WGPUBuffer three[3];
        for (int i = 0; i < 3; i++) three[i] = new_buffer(D, 16, WGPUBufferUsage_Storage, values[i]);
        WGPUBindGroupEntryExtras ax = { .chain = { .sType = (WGPUSType)WGPUSType_BindGroupEntryExtras }, .buffers = three, .bufferCount = 3 };
        WGPUBindGroupEntry ae[2] = { { .nextInChain = &ax.chain, .size = WGPU_WHOLE_SIZE }, { .binding = 1, .buffer = b, .size = 16 } };
        WGPUBindGroup ag = NULL;
        WORKS(ag = wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = al, .entryCount = 2, .entries = ae }));
        WGPUPipelineLayout apl = new_pipeline_layout(al, 0);
        WGPUShaderModule am = NULL;
        WORKS(am = new_shader(D, "struct V { x: u32 }\n@group(0) @binding(0) var<storage, read> all: binding_array<V, 3>;\n@group(0) @binding(1) var<storage, read_write> sum: u32;\n@compute @workgroup_size(1) fn main() { sum = all[0].x + all[1].x + all[2].x; }\n"));
        WGPUComputePipeline ap = NULL;
        WORKS(ap = wgpuDeviceCreateComputePipeline(D, (&(WGPUComputePipelineDescriptor){ .layout = apl, .compute = { .module = am, .entryPoint = S("main") } })));
        c = wgpuDeviceCreateCommandEncoder(D, NULL);
        s = wgpuCommandEncoderBeginComputePass(c, NULL);
        wgpuComputePassEncoderSetPipeline(s, ap);
        wgpuComputePassEncoderSetBindGroup(s, 0, ag, 0, NULL);
        wgpuComputePassEncoderDispatchWorkgroups(s, 1, 1, 1);
        wgpuComputePassEncoderRelease(s); // Without an end, which is then here.
        submit(D, Q, c);
        read_back(D, Q, b, 0, 16, out);
        CHECK(out[0] == 975, " but %u", out[0]);
        for (int i = 0; i < 3; i++) wgpuBufferRelease(three[i]);
        wgpuComputePipelineRelease(ap); wgpuShaderModuleRelease(am); wgpuPipelineLayoutRelease(apl); wgpuBindGroupRelease(ag); wgpuBindGroupLayoutRelease(al);
    }
    wgpuBufferRelease(b); wgpuBufferRelease(results); wgpuBufferRelease(indirect); wgpuBindGroupRelease(g); wgpuComputePipelineRelease(p); wgpuShaderModuleRelease(m); wgpuPipelineLayoutRelease(pl); wgpuBindGroupLayoutRelease(l);
}

// Every way to draw fills a cell of 8 by 8 pixels, of the 64 that there are.
#define SIDE 64
static const char *DRAWS =
    "struct Cell { at: vec4f, color: vec4f }\n@group(0) @binding(0) var<uniform> cell: Cell;\n@group(0) @binding(1) var t: texture_2d<f32>;\n@group(0) @binding(2) var s: sampler;\n"
    "fn corner(i: u32) -> vec4f { let c = vec2f(f32(i & 1u), f32(i >> 1u)); let p = (cell.at.xy + c) / 8.0; return vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, cell.at.z, 1.0); }\n"
    "@vertex fn plain(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return corner(i); }\n"
    "@vertex fn fed(@location(0) i: u32) -> @builtin(position) vec4f { return corner(i); }\n"
    "@fragment fn paint() -> @location(0) vec4f { return cell.color; }\n"
    "@fragment fn sample() -> @location(0) vec4f { return textureSampleLevel(t, s, vec2f(5.0, 5.0), 0.0); }\n";
static WGPURenderPipelineDescriptor RD;
static WGPUColorTargetState TARGET;
static WGPUFragmentState FRAGMENT;
static WGPUDepthStencilState DEPTH;
static void describe(WGPUShaderModule m, WGPUPipelineLayout l) {
    TARGET = (WGPUColorTargetState){ .format = WGPUTextureFormat_RGBA8Unorm, .writeMask = WGPUColorWriteMask_All };
    FRAGMENT = (WGPUFragmentState){ .module = m, .entryPoint = S("paint"), .targetCount = 1, .targets = &TARGET };
    DEPTH = (WGPUDepthStencilState)WGPU_DEPTH_STENCIL_STATE_INIT;
    DEPTH.format = WGPUTextureFormat_Depth24PlusStencil8;
    DEPTH.depthWriteEnabled = WGPUOptionalBool_False;
    DEPTH.stencilReadMask = DEPTH.stencilWriteMask = 0xff;
    RD = (WGPURenderPipelineDescriptor)WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;
    RD.layout = l;
    RD.vertex.module = m;
    RD.vertex.entryPoint = S("plain");
    RD.primitive.topology = WGPUPrimitiveTopology_TriangleStrip;
    RD.depthStencil = &DEPTH;
    RD.fragment = &FRAGMENT;
}

static void render(void) {
    int border = has(WGPUNativeFeature_AddressModeClampToBorder), swizzle = has(WGPUFeatureName_TextureComponentSwizzle), stats = has(WGPUNativeFeature_PipelineStatisticsQuery), many = has(WGPUNativeFeature_MultiDrawIndirectCount);
    WGPUTexture target = new_texture(SIDE, SIDE, WGPUTextureFormat_RGBA8Unorm, WGPUTextureUsage_RenderAttachment | WGPUTextureUsage_CopySrc), depth = new_texture(SIDE, SIDE, WGPUTextureFormat_Depth24PlusStencil8, WGPUTextureUsage_RenderAttachment);
    WGPUTexture small = new_texture(1, 1, WGPUTextureFormat_RGBA8Unorm, WGPUTextureUsage_TextureBinding | WGPUTextureUsage_CopyDst);
    WGPUTextureView tv = wgpuTextureCreateView(target, NULL), dv = wgpuTextureCreateView(depth, NULL);
    uint32_t red = 0xff0000ffu;
    WGPUTexelCopyTextureInfo to = { .texture = small, .aspect = WGPUTextureAspect_All };
    WGPUTexelCopyBufferLayout one = { .bytesPerRow = 4, .rowsPerImage = 1 };
    WGPUExtent3D unit = { 1, 1, 1 };
    wgpuQueueWriteTexture(Q, &to, &red, 4, &one, &unit);
    // Red is read as blue.
    WGPUTextureComponentSwizzleDescriptor z = { .chain = { .sType = WGPUSType_TextureComponentSwizzleDescriptor }, .swizzle = { WGPUComponentSwizzle_Zero, WGPUComponentSwizzle_G, WGPUComponentSwizzle_R, WGPUComponentSwizzle_One } };
    WGPUTextureViewDescriptor vd = WGPU_TEXTURE_VIEW_DESCRIPTOR_INIT;
    if (swizzle) vd.nextInChain = &z.chain;
    WGPUTextureView sv = NULL;
    WORKS(sv = wgpuTextureCreateView(small, &vd));
    // Out of the texture there is white, if there can be a border, and otherwise its edge.
    WGPUSamplerDescriptorExtras bx = { .chain = { .sType = (WGPUSType)WGPUSType_SamplerDescriptorExtras }, .samplerBorderColor = WGPUSamplerBorderColor_OpaqueWhite };
    WGPUSamplerDescriptor sd = WGPU_SAMPLER_DESCRIPTOR_INIT;
    WGPUSampler edge = wgpuDeviceCreateSampler(D, &sd), sampler = NULL;
    if (border) { sd.nextInChain = &bx.chain; sd.addressModeU = sd.addressModeV = sd.addressModeW = (WGPUAddressMode)WGPUNativeAddressMode_ClampToBorder; }
    WORKS(sampler = wgpuDeviceCreateSampler(D, &sd));

    float cells[64][64] = { { 0 } };
    uint32_t colors[64];
    for (int i = 0; i < 64; i++) {
        uint8_t c[4] = { (uint8_t)(i * 4), (uint8_t)(255 - i * 3), (uint8_t)(i * 7), 255 };
        memcpy(&colors[i], c, 4);
        cells[i][0] = (float)(i % 8); cells[i][1] = (float)(i / 8); cells[i][2] = 0.5f;
        for (int k = 0; k < 4; k++) cells[i][4 + k] = c[k] / 255.0f;
    }
    WGPUBuffer uniforms = new_buffer(D, sizeof cells, WGPUBufferUsage_Uniform, cells);
    uint32_t vertices[4] = { 0, 1, 2, 3 }, args[64] = { 0 };
    uint16_t indices[8] = { 9, 9, 0, 1, 2, 3 }; // The first two are never read.
    WGPUBuffer vb = new_buffer(D, 16, WGPUBufferUsage_Vertex, vertices), ib = new_buffer(D, 16, WGPUBufferUsage_Index, indices);
    uint32_t draw[4] = { 4, 1, 0, 0 }, indexed[5] = { 4, 1, 2, 0, 0 };
    memcpy(args, draw, 16); memcpy(args + 4, draw, 16); memcpy(args + 8, indexed, 20); memcpy(args + 13, indexed, 20);
    args[20] = 1;
    WGPUBuffer ab = new_buffer(D, sizeof args, WGPUBufferUsage_Indirect, args);

    WGPUBindGroupLayoutEntry le[3] = { WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT, WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT, WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT };
    for (int i = 0; i < 3; i++) { le[i].binding = (uint32_t)i; le[i].visibility = WGPUShaderStage_Vertex | WGPUShaderStage_Fragment; }
    le[0].buffer.type = WGPUBufferBindingType_Uniform;
    le[0].buffer.hasDynamicOffset = 1;
    le[1].texture.sampleType = WGPUTextureSampleType_Float;
    le[1].texture.viewDimension = WGPUTextureViewDimension_2D;
    le[2].sampler.type = WGPUSamplerBindingType_Filtering;
    WGPUBindGroupLayout l = new_layout(le, 3);
    WGPUPipelineLayout pl = new_pipeline_layout(l, 0);
    WGPUBindGroupEntry ge[3] = { { .binding = 0, .buffer = uniforms, .size = 32 }, { .binding = 1, .textureView = sv }, { .binding = 2, .sampler = sampler } };
    WGPUBindGroup g = wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = l, .entryCount = 3, .entries = ge });
    ge[2].sampler = edge;
    WGPUBindGroup g2 = wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = l, .entryCount = 3, .entries = ge });
    WGPUShaderModule m = new_shader(D, DRAWS);
    describe(m, pl);
    Heard h = { 0 };
    wgpuDeviceCreateRenderPipelineAsync(D, &RD, (WGPUCreateRenderPipelineAsyncCallbackInfo){ .callback = on_render, .userdata1 = &h });
    CHECK(h.calls == 1 && h.status == WGPUCreatePipelineAsyncStatus_Success && h.made, " but %s", h.text);
    WGPURenderPipeline plain = h.made, fed, textured, blended, stenciled, writes, lines = NULL;
    wgpuRenderPipelineAddRef(plain);
    wgpuRenderPipelineRelease(plain);
    WGPUBindGroupLayout got = wgpuRenderPipelineGetBindGroupLayout(plain, 0);
    CHECK(got != NULL);
    wgpuBindGroupLayoutRelease(got);
    WGPUVertexAttribute at = { .format = WGPUVertexFormat_Uint32 };
    WGPUVertexBufferLayout vl = { .stepMode = WGPUVertexStepMode_Vertex, .arrayStride = 4, .attributeCount = 1, .attributes = &at };
    RD.vertex.entryPoint = S("fed"); RD.vertex.bufferCount = 1; RD.vertex.buffers = &vl; RD.primitive.stripIndexFormat = WGPUIndexFormat_Uint16;
    WORKS(fed = wgpuDeviceCreateRenderPipeline(D, &RD));
    at.format = (WGPUVertexFormat)999;
    FAILS("vertex attribute", CHECK(!wgpuDeviceCreateRenderPipeline(D, &RD)));
    describe(m, pl); FRAGMENT.entryPoint = S("sample");
    WORKS(textured = wgpuDeviceCreateRenderPipeline(D, &RD));
    describe(m, pl);
    WGPUBlendState blend = { .color = { WGPUBlendOperation_Add, WGPUBlendFactor_Constant, WGPUBlendFactor_Zero }, .alpha = { WGPUBlendOperation_Add, WGPUBlendFactor_One, WGPUBlendFactor_Zero } };
    TARGET.blend = &blend;
    WORKS(blended = wgpuDeviceCreateRenderPipeline(D, &RD));
    describe(m, pl); DEPTH.stencilFront.passOp = DEPTH.stencilBack.passOp = WGPUStencilOperation_Replace;
    WORKS(writes = wgpuDeviceCreateRenderPipeline(D, &RD));
    describe(m, pl); DEPTH.stencilFront.compare = DEPTH.stencilBack.compare = WGPUCompareFunction_Equal;
    WORKS(stenciled = wgpuDeviceCreateRenderPipeline(D, &RD));
    if (has(WGPUNativeFeature_PolygonModeLine)) {
        describe(m, pl);
        WGPUPrimitiveStateExtras px = { .chain = { .sType = (WGPUSType)WGPUSType_PrimitiveStateExtras }, .polygonMode = WGPUPolygonMode_Line };
        RD.primitive.nextInChain = &px.chain;
        WORKS(lines = wgpuDeviceCreateRenderPipeline(D, &RD));
    }
    describe(m, pl); DEPTH.format = (WGPUTextureFormat)9999;
    FAILS("9999", CHECK(!wgpuDeviceCreateRenderPipeline(D, &RD)));

    uint8_t expected[64] = { 0 };
    uint32_t other[64];
    memcpy(other, colors, sizeof other);
    #define CELL(on, group, n) do { uint32_t o_ = (uint32_t)(n) * 256; wgpu##on##SetBindGroup(e, 0, group, 1, &o_); expected[n] = 1; } while (0)

    // Two bundles, one for each kind of draw.
    WGPUTextureFormat f = WGPUTextureFormat_RGBA8Unorm;
    WGPURenderBundleEncoderDescriptor bd = WGPU_RENDER_BUNDLE_ENCODER_DESCRIPTOR_INIT;
    bd.colorFormatCount = 1; bd.colorFormats = &f; bd.depthStencilFormat = WGPUTextureFormat_Depth24PlusStencil8;
    WGPURenderBundle bundles[2];
    {
        WGPURenderBundleEncoder e = wgpuDeviceCreateRenderBundleEncoder(D, &bd);
        wgpuRenderBundleEncoderAddRef(e);
        wgpuRenderBundleEncoderRelease(e);
        wgpuRenderBundleEncoderSetLabel(e, S("a bundle"));
        wgpuRenderBundleEncoderPushDebugGroup(e, S("group"));
        wgpuRenderBundleEncoderInsertDebugMarker(e, S("marker"));
        wgpuRenderBundleEncoderSetPipeline(e, plain);
        CELL(RenderBundleEncoder, g, 40);
        wgpuRenderBundleEncoderDraw(e, 4, 1, 0, 0);
        CELL(RenderBundleEncoder, g, 41);
        wgpuRenderBundleEncoderDrawIndirect(e, ab, 0);
        wgpuRenderBundleEncoderPopDebugGroup(e);
        WORKS(bundles[0] = wgpuRenderBundleEncoderFinish(e, &(WGPURenderBundleDescriptor){ .label = S("first") }));
        FAILS("ended", CHECK(!wgpuRenderBundleEncoderFinish(e, NULL)));
        wgpuRenderBundleEncoderRelease(e);
        e = wgpuDeviceCreateRenderBundleEncoder(D, &bd);
        wgpuRenderBundleEncoderSetPipeline(e, fed);
        wgpuRenderBundleEncoderSetVertexBuffer(e, 0, vb, 0, WGPU_WHOLE_SIZE);
        wgpuRenderBundleEncoderSetIndexBuffer(e, ib, WGPUIndexFormat_Uint16, 0, WGPU_WHOLE_SIZE);
        CELL(RenderBundleEncoder, g, 42);
        wgpuRenderBundleEncoderDrawIndexed(e, 4, 1, 2, 0, 0);
        CELL(RenderBundleEncoder, g, 43);
        wgpuRenderBundleEncoderDrawIndexedIndirect(e, ab, 32);
        WORKS(bundles[1] = wgpuRenderBundleEncoderFinish(e, NULL));
        wgpuRenderBundleEncoderRelease(e);
        wgpuRenderBundleAddRef(bundles[0]);
        wgpuRenderBundleRelease(bundles[0]);
        wgpuRenderBundleEncoderRelease(wgpuDeviceCreateRenderBundleEncoder(D, &bd)); // Never finished.
    }

    WGPUQuerySet seen = wgpuDeviceCreateQuerySet(D, &(WGPUQuerySetDescriptor){ .type = WGPUQueryType_Occlusion, .count = 2 }), counts = NULL;
    CHECK(wgpuQuerySetGetType(seen) == WGPUQueryType_Occlusion);
    if (stats) {
        WGPUPipelineStatisticName which = WGPUPipelineStatisticName_VertexShaderInvocations;
        WGPUQuerySetDescriptorExtras x = { .chain = { .sType = (WGPUSType)WGPUSType_QuerySetDescriptorExtras }, .pipelineStatistics = &which, .pipelineStatisticCount = 1 };
        counts = wgpuDeviceCreateQuerySet(D, &(WGPUQuerySetDescriptor){ .nextInChain = &x.chain, .type = (WGPUQueryType)WGPUNativeQueryType_PipelineStatistics, .count = 1 });
    }
    WGPUBuffer results = new_buffer(D, 512, WGPUBufferUsage_QueryResolve | WGPUBufferUsage_CopySrc, NULL);
    WGPURenderPassColorAttachment ca = WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;
    ca.view = tv; ca.loadOp = WGPULoadOp_Clear; ca.storeOp = WGPUStoreOp_Store; ca.clearValue = (WGPUColor){ 0, 0, 0, 1 };
    WGPURenderPassDepthStencilAttachment da = WGPU_RENDER_PASS_DEPTH_STENCIL_ATTACHMENT_INIT;
    da.view = dv; da.depthLoadOp = WGPULoadOp_Clear; da.depthStoreOp = WGPUStoreOp_Discard; da.depthClearValue = 1; da.stencilLoadOp = WGPULoadOp_Clear; da.stencilStoreOp = WGPUStoreOp_Discard;
    WGPURenderPassDescriptor pd = { .label = S("draws"), .colorAttachmentCount = 1, .colorAttachments = &ca, .depthStencilAttachment = &da, .occlusionQuerySet = seen };
    WGPUCommandEncoder c = wgpuDeviceCreateCommandEncoder(D, NULL);
    watch();
    WGPURenderPassEncoder e = wgpuCommandEncoderBeginRenderPass(c, &pd);
    wgpuRenderPassEncoderAddRef(e);
    wgpuRenderPassEncoderRelease(e);
    wgpuRenderPassEncoderSetLabel(e, S("draws all"));
    wgpuRenderPassEncoderExecuteBundles(e, 2, bundles);
    wgpuRenderPassEncoderPushDebugGroup(e, S("group"));
    wgpuRenderPassEncoderInsertDebugMarker(e, S("marker"));
    wgpuRenderPassEncoderSetPipeline(e, plain);
    if (stats) wgpuRenderPassEncoderBeginPipelineStatisticsQuery(e, counts, 0);
    wgpuRenderPassEncoderBeginOcclusionQuery(e, 0);
    CELL(RenderPassEncoder, g, 0); wgpuRenderPassEncoderDraw(e, 4, 1, 0, 0);
    wgpuRenderPassEncoderEndOcclusionQuery(e);
    if (stats) wgpuRenderPassEncoderEndPipelineStatisticsQuery(e);
    wgpuRenderPassEncoderBeginOcclusionQuery(e, 1);
    wgpuRenderPassEncoderEndOcclusionQuery(e);
    CELL(RenderPassEncoder, g, 1); wgpuRenderPassEncoderDrawIndirect(e, ab, 0);
    CELL(RenderPassEncoder, g, 2); wgpuRenderPassEncoderMultiDrawIndirect(e, ab, 0, 2);
    if (many) { CELL(RenderPassEncoder, g, 3); wgpuRenderPassEncoderMultiDrawIndirectCount(e, ab, 0, ab, 80, 2); }
    if (has(WGPUNativeFeature_TimestampQueryInsidePasses)) {
        WGPUQuerySet t = wgpuDeviceCreateQuerySet(D, &(WGPUQuerySetDescriptor){ .type = WGPUQueryType_Timestamp, .count = 1 });
        wgpuRenderPassEncoderWriteTimestamp(e, t, 0);
        wgpuQuerySetRelease(t);
    }
    // Only the left half of this cell, and then only its lower half.
    CELL(RenderPassEncoder, g, 8); wgpuRenderPassEncoderSetScissorRect(e, 0, 8, 4, 8); wgpuRenderPassEncoderDraw(e, 4, 1, 0, 0);
    CELL(RenderPassEncoder, g, 9); wgpuRenderPassEncoderSetScissorRect(e, 8, 12, 8, 4); wgpuRenderPassEncoderDraw(e, 4, 1, 0, 0);
    wgpuRenderPassEncoderSetScissorRect(e, 0, 0, SIDE, SIDE);
    // Cell 0 goes where cell 63 is.
    CELL(RenderPassEncoder, g, 0); wgpuRenderPassEncoderSetViewport(e, 56, 56, SIDE, SIDE, 0, 1); wgpuRenderPassEncoderDraw(e, 4, 1, 0, 0);
    expected[63] = 1; other[63] = colors[0];
    wgpuRenderPassEncoderSetViewport(e, 0, 0, SIDE, SIDE, 0, 1);
    wgpuRenderPassEncoderSetPipeline(e, blended);
    CELL(RenderPassEncoder, g, 10); wgpuRenderPassEncoderSetBlendConstant(e, &(WGPUColor){ 0, 1, 0, 1 }); wgpuRenderPassEncoderDraw(e, 4, 1, 0, 0);
    other[10] = colors[10] & 0xff00ff00u;
    // The stencil is 1 in this cell alone.
    wgpuRenderPassEncoderSetStencilReference(e, 1);
    wgpuRenderPassEncoderSetPipeline(e, writes);
    CELL(RenderPassEncoder, g, 11); wgpuRenderPassEncoderDraw(e, 4, 1, 0, 0);
    wgpuRenderPassEncoderSetPipeline(e, stenciled);
    CELL(RenderPassEncoder, g, 12); wgpuRenderPassEncoderDraw(e, 4, 1, 0, 0);
    expected[12] = 0;
    wgpuRenderPassEncoderSetStencilReference(e, 0);
    CELL(RenderPassEncoder, g, 13); wgpuRenderPassEncoderDraw(e, 4, 1, 0, 0);
    wgpuRenderPassEncoderSetPipeline(e, textured);
    CELL(RenderPassEncoder, g, 14); wgpuRenderPassEncoderDraw(e, 4, 1, 0, 0);
    CELL(RenderPassEncoder, g2, 15); wgpuRenderPassEncoderDraw(e, 4, 1, 0, 0);
    other[15] = swizzle ? 0xffff0000u : red;
    other[14] = !border ? other[15] : swizzle ? 0xffffff00u : 0xffffffffu;
    wgpuRenderPassEncoderSetPipeline(e, fed);
    wgpuRenderPassEncoderSetVertexBuffer(e, 0, vb, 0, 16);
    wgpuRenderPassEncoderSetIndexBuffer(e, ib, WGPUIndexFormat_Uint16, 0, 16);
    CELL(RenderPassEncoder, g, 16); wgpuRenderPassEncoderDraw(e, 4, 1, 0, 0);
    CELL(RenderPassEncoder, g, 17); wgpuRenderPassEncoderDrawIndexed(e, 4, 1, 2, 0, 0);
    CELL(RenderPassEncoder, g, 18); wgpuRenderPassEncoderDrawIndexedIndirect(e, ab, 32);
    CELL(RenderPassEncoder, g, 19); wgpuRenderPassEncoderMultiDrawIndexedIndirect(e, ab, 32, 2);
    if (many) { CELL(RenderPassEncoder, g, 20); wgpuRenderPassEncoderMultiDrawIndexedIndirectCount(e, ab, 32, ab, 80, 2); }
    if (lines) { wgpuRenderPassEncoderSetPipeline(e, lines); CELL(RenderPassEncoder, g, 27); wgpuRenderPassEncoderDraw(e, 4, 1, 0, 0); }
    wgpuRenderPassEncoderPopDebugGroup(e);
    wgpuRenderPassEncoderEnd(e);
    Heard all = caught();
    CHECK(all.kind == WGPUErrorType_NoError, " but %s", all.text);
    FAILS("ended", wgpuRenderPassEncoderDraw(e, 3, 1, 0, 0));
    wgpuRenderPassEncoderRelease(e);
    wgpuCommandEncoderResolveQuerySet(c, seen, 0, 2, results, 0);
    if (stats) wgpuCommandEncoderResolveQuerySet(c, counts, 0, 1, results, 256);
    WORKS(submit(D, Q, c));

    uint32_t picture[SIDE * SIDE];
    read_texture(target, SIDE, SIDE, picture);
    for (int i = 0; i < 64; i++) {
        int x = i % 8 * 8, y = i / 8 * 8;
        uint32_t want = expected[i] ? other[i] : 0xff000000u, middle = picture[(y + 4) * SIDE + x + 3], first = picture[(y + 1) * SIDE + x + 1], last = picture[(y + 6) * SIDE + x + 6];
        if (i == 8) CHECK(middle == want && last == 0xff000000u, " in cell 8");
        else if (i == 9) CHECK(middle == want && first == 0xff000000u, " in cell 9");
        else if (i == 27) CHECK(!lines || last == 0xff000000u, " in cell 27, which only has lines");
        else CHECK(middle == want && first == want && last == want, " in cell %d: %08x and not %08x", i, middle, want);
    }
    uint64_t q[2] = { 0 };
    read_back(D, Q, results, 0, 16, q);
    CHECK(q[0] != 0 && q[1] == 0);
    if (stats) { read_back(D, Q, results, 256, 16, q); CHECK(q[0] == 4, " but %d", (int)q[0]); }

    // What a pass has to say, and did not.
    c = wgpuDeviceCreateCommandEncoder(D, NULL);
    ca.loadOp = WGPULoadOp_Undefined;
    FAILS("load op", e = wgpuCommandEncoderBeginRenderPass(c, &pd));
    wgpuRenderPassEncoderEnd(e);
    wgpuRenderPassEncoderRelease(e);
    ca.loadOp = WGPULoadOp_Load; da.stencilLoadOp = WGPULoadOp_Undefined;
    FAILS("stencil", e = wgpuCommandEncoderBeginRenderPass(c, &pd));
    wgpuRenderPassEncoderEnd(e);
    wgpuRenderPassEncoderRelease(e);
    wgpuCommandEncoderRelease(c);

    // Immediate data of a pass and of a bundle.
    if (has(WGPUNativeFeature_Immediates)) {
        WGPUPipelineLayout ipl = wgpuDeviceCreatePipelineLayout(D, &(WGPUPipelineLayoutDescriptor){ .immediateSize = 16 });
        WGPUShaderModule im = new_shader(D, "var<immediate> c: vec4f;\n@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0); }\n@fragment fn fs() -> @location(0) vec4f { return c; }\n");
        describe(im, ipl);
        RD.vertex.entryPoint = S("vs"); FRAGMENT.entryPoint = S("fs"); RD.depthStencil = NULL; RD.primitive.topology = WGPUPrimitiveTopology_TriangleList;
        WGPURenderPipeline ip = wgpuDeviceCreateRenderPipeline(D, &RD);
        float green[4] = { 0, 1, 0, 1 }, blue[4] = { 0, 0, 1, 1 };
        bd.depthStencilFormat = WGPUTextureFormat_Undefined;
        WGPURenderBundleEncoder b = wgpuDeviceCreateRenderBundleEncoder(D, &bd);
        wgpuRenderBundleEncoderSetPipeline(b, ip);
        wgpuRenderBundleEncoderSetImmediates(b, 0, blue, 16);
        wgpuRenderBundleEncoderDraw(b, 3, 1, 0, 0);
        WGPURenderBundle blues = wgpuRenderBundleEncoderFinish(b, NULL);
        wgpuRenderBundleEncoderRelease(b);
        for (int i = 0; i < 2; i++) {
            c = wgpuDeviceCreateCommandEncoder(D, NULL);
            pd = (WGPURenderPassDescriptor){ .colorAttachmentCount = 1, .colorAttachments = &ca };
            e = wgpuCommandEncoderBeginRenderPass(c, &pd);
            if (i) wgpuRenderPassEncoderExecuteBundles(e, 1, &blues);
            else { wgpuRenderPassEncoderSetPipeline(e, ip); wgpuRenderPassEncoderSetImmediates(e, 0, green, 16); wgpuRenderPassEncoderDraw(e, 3, 1, 0, 0); }
            wgpuRenderPassEncoderEnd(e);
            wgpuRenderPassEncoderRelease(e);
            WORKS(submit(D, Q, c));
            read_texture(target, SIDE, SIDE, picture);
            CHECK(picture[2000] == (i ? 0xffff0000u : 0xff00ff00u), " but %08x", picture[2000]);
        }
        wgpuRenderBundleRelease(blues); wgpuRenderPipelineRelease(ip); wgpuShaderModuleRelease(im); wgpuPipelineLayoutRelease(ipl);
    }

    // Arrays of textures and of samplers.
    if (has(WGPUNativeFeature_TextureBindingArray)) {
        WGPUBindGroupLayoutEntryExtras x = { .chain = { .sType = (WGPUSType)WGPUSType_BindGroupLayoutEntryExtras }, .count = 2 };
        WGPUBindGroupLayoutEntry e2[2] = { WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT, WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT };
        e2[0].nextInChain = e2[1].nextInChain = &x.chain;
        e2[1].binding = 1;
        e2[0].visibility = e2[1].visibility = WGPUShaderStage_Fragment;
        e2[0].texture.sampleType = WGPUTextureSampleType_Float; e2[0].texture.viewDimension = WGPUTextureViewDimension_2D;
        e2[1].sampler.type = WGPUSamplerBindingType_Filtering;
        WGPUBindGroupLayout al = NULL;
        WORKS(al = new_layout(e2, 2));
        WGPUTextureView views[2] = { sv, sv };
        WGPUSampler samplers[2] = { edge, sampler };
        WGPUBindGroupEntryExtras vx = { .chain = { .sType = (WGPUSType)WGPUSType_BindGroupEntryExtras }, .textureViews = views, .textureViewCount = 2 }, sx = { .chain = { .sType = (WGPUSType)WGPUSType_BindGroupEntryExtras }, .samplers = samplers, .samplerCount = 2 };
        WGPUBindGroupEntry ae[2] = { { .nextInChain = &vx.chain }, { .nextInChain = &sx.chain, .binding = 1 } };
        WORKS(wgpuBindGroupRelease(wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = al, .entryCount = 2, .entries = ae })));
        vx.textureViewCount = 1;
        FAILS("", wgpuBindGroupRelease(wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = al, .entryCount = 2, .entries = ae })));
        wgpuBindGroupLayoutRelease(al);
    }
    if (lines) wgpuRenderPipelineRelease(lines);
    if (counts) wgpuQuerySetRelease(counts);
    WGPURenderPipeline ps[] = { plain, fed, textured, blended, stenciled, writes };
    for (int i = 0; i < 6; i++) wgpuRenderPipelineRelease(ps[i]);
    WGPUBuffer bs[] = { uniforms, vb, ib, ab, results };
    for (int i = 0; i < 5; i++) wgpuBufferRelease(bs[i]);
    wgpuRenderBundleRelease(bundles[0]); wgpuRenderBundleRelease(bundles[1]); wgpuQuerySetRelease(seen); wgpuBindGroupRelease(g); wgpuBindGroupRelease(g2); wgpuBindGroupLayoutRelease(l); wgpuPipelineLayoutRelease(pl); wgpuShaderModuleRelease(m);
    wgpuSamplerRelease(sampler); wgpuSamplerRelease(edge); wgpuTextureViewRelease(tv); wgpuTextureViewRelease(dv); wgpuTextureViewRelease(sv); wgpuTextureRelease(target); wgpuTextureRelease(depth); wgpuTextureRelease(small);
}

// Errors tell the label that something has now.
static void labels(void) {
    WGPUBuffer b = new_buffer(D, 16, WGPUBufferUsage_Uniform, NULL);
    wgpuBufferSetLabel(b, S("renamed buffer"));
    uint32_t x = 0;
    FAILS("renamed buffer", wgpuQueueWriteBuffer(Q, b, 0, &x, 4));
    wgpuBufferSetLabel(b, (WGPUStringView){ "short and long", 5 });
    watch();
    wgpuQueueWriteBuffer(Q, b, 0, &x, 4);
    Heard h = caught();
    CHECK(strstr(h.text, "'short'"), " but %s", h.text);
    WGPUTexture t = new_texture(4, 4, WGPUTextureFormat_RGBA8Unorm, WGPUTextureUsage_CopySrc);
    wgpuTextureSetLabel(t, S("renamed texture"));
    WGPUTexelCopyTextureInfo to = { .texture = t, .aspect = WGPUTextureAspect_All };
    WGPUTexelCopyBufferLayout l = { .bytesPerRow = 256, .rowsPerImage = 1 };
    WGPUExtent3D one = { 1, 1, 1 };
    FAILS("renamed texture", wgpuQueueWriteTexture(Q, &to, &x, 4, &l, &one));
    WGPUCommandEncoder e = wgpuDeviceCreateCommandEncoder(D, NULL);
    wgpuCommandEncoderSetLabel(e, S("renamed encoder"));
    wgpuCommandEncoderClearBuffer(e, b, 0, 16);
    FAILS("renamed encoder", wgpuCommandBufferRelease(wgpuCommandEncoderFinish(e, NULL)));
    wgpuCommandEncoderRelease(e);

    // The others, on things that are there.
    WGPUShaderModule m = new_shader(D, "@group(0) @binding(0) var<uniform> u: vec4f;\n@compute @workgroup_size(1) fn main() { _ = u; }\n@vertex fn vs() -> @builtin(position) vec4f { return u; }\n");
    wgpuShaderModuleSetLabel(m, S("m"));
    WGPUComputePipeline p = wgpuDeviceCreateComputePipeline(D, &(WGPUComputePipelineDescriptor){ .compute = { .module = m } });
    uint32_t miss = 1;
    BGPUMetalPipelineOptions options = { .miss = &miss };
    WGPUComputePipeline extra = bgpu_native_metal_compute(D, &(WGPUComputePipelineDescriptor){ .compute = { .module = m } }, &options);
    CHECK(extra && !miss);
    wgpuComputePipelineRelease(extra);
    wgpuComputePipelineSetLabel(p, S("p"));
    WGPUBindGroupLayout bl = wgpuComputePipelineGetBindGroupLayout(p, 0);
    wgpuBindGroupLayoutSetLabel(bl, S("bl"));
    WGPUBindGroupEntry ge = { .buffer = b, .size = 16 };
    WGPUBindGroup g = wgpuDeviceCreateBindGroup(D, &(WGPUBindGroupDescriptor){ .layout = bl, .entryCount = 1, .entries = &ge });
    wgpuBindGroupSetLabel(g, S("g"));
    WGPUPipelineLayout pl = wgpuDeviceCreatePipelineLayout(D, &(WGPUPipelineLayoutDescriptor){ 0 });
    wgpuPipelineLayoutSetLabel(pl, S("pl"));
    WGPURenderPipelineDescriptor rd = WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;
    WGPUDepthStencilState z = WGPU_DEPTH_STENCIL_STATE_INIT;
    z.format = WGPUTextureFormat_Depth32Float; z.depthWriteEnabled = WGPUOptionalBool_True;
    rd.vertex.module = m; rd.depthStencil = &z;
    WGPURenderPipeline rp = NULL;
    WORKS(rp = wgpuDeviceCreateRenderPipeline(D, &rd));
    wgpuRenderPipelineSetLabel(rp, S("rp"));
    WGPUSampler s = wgpuDeviceCreateSampler(D, NULL);
    wgpuSamplerSetLabel(s, S("s"));
    WGPUTexture t2 = new_texture(4, 4, WGPUTextureFormat_RGBA8Unorm, WGPUTextureUsage_TextureBinding);
    WGPUTextureView v = wgpuTextureCreateView(t2, NULL);
    wgpuTextureViewSetLabel(v, S("v"));
    WGPUQuerySet q = wgpuDeviceCreateQuerySet(D, &(WGPUQuerySetDescriptor){ .type = WGPUQueryType_Occlusion, .count = 1 });
    wgpuQuerySetSetLabel(q, S("q"));
    WGPUTextureFormat f = WGPUTextureFormat_RGBA8Unorm;
    WGPURenderBundleEncoderDescriptor bd = WGPU_RENDER_BUNDLE_ENCODER_DESCRIPTOR_INIT;
    bd.colorFormatCount = 1; bd.colorFormats = &f;
    WGPURenderBundleEncoder be = wgpuDeviceCreateRenderBundleEncoder(D, &bd);
    WGPURenderBundle rb = wgpuRenderBundleEncoderFinish(be, NULL);
    wgpuRenderBundleSetLabel(rb, S("rb"));
    wgpuQueueSetLabel(Q, S("q"));
    wgpuDeviceSetLabel(D, S("d"));

    WGPUGlobalReport r;
    wgpuGenerateReport(I, &r);
    CHECK(r.surfaces.numAllocated == 0 && r.hub.adapters.numKeptFromUser == 1 && r.hub.devices.numAllocated == 1 && r.hub.queues.numAllocated == 1);
    CHECK(r.hub.computePipelines.numKeptFromUser == 1 && r.hub.renderPipelines.numKeptFromUser == 1 && r.hub.samplers.numKeptFromUser == 1 && r.hub.querySets.numKeptFromUser == 1 && r.hub.renderBundles.numKeptFromUser == 1);
    CHECK(r.hub.buffers.numKeptFromUser == 1 && r.hub.textures.numKeptFromUser == 2 && r.hub.textureViews.numKeptFromUser == 1 && r.hub.bindGroups.numKeptFromUser == 1 && r.hub.shaderModules.numKeptFromUser == 1);
    CHECK(r.hub.buffers.numAllocated == r.hub.buffers.numKeptFromUser + r.hub.buffers.numReleasedFromUser && r.hub.buffers.elementSize > 0);
    wgpuBufferRelease(b); wgpuTextureRelease(t); wgpuTextureRelease(t2); wgpuShaderModuleRelease(m); wgpuComputePipelineRelease(p); wgpuBindGroupLayoutRelease(bl); wgpuBindGroupRelease(g); wgpuPipelineLayoutRelease(pl);
    wgpuRenderPipelineRelease(rp); wgpuSamplerRelease(s); wgpuTextureViewRelease(v); wgpuQuerySetRelease(q); wgpuRenderBundleEncoderRelease(be); wgpuRenderBundleRelease(rb);
    // What waits to be submitted keeps what it uses.
    wgpuQueueSubmit(Q, 0, NULL);
    wgpuDevicePoll(D, 1, NULL);
    wgpuGenerateReport(I, &r);
    WGPURegistryReport none[] = { r.hub.buffers, r.hub.textures, r.hub.textureViews, r.hub.samplers, r.hub.shaderModules, r.hub.bindGroups, r.hub.bindGroupLayouts, r.hub.pipelineLayouts, r.hub.computePipelines, r.hub.renderPipelines, r.hub.querySets, r.hub.renderBundles, r.hub.commandBuffers, r.hub.pipelineCaches };
    for (size_t i = 0; i < sizeof none / sizeof none[0]; i++) CHECK(none[i].numAllocated == 0, " but %zu are left of kind %zu", none[i].numAllocated, i);
}

static void loss(void) {
    WGPUFutureWaitInfo f = { .future = wgpuDeviceGetLostFuture(D) };
    CHECK(f.future.id == wgpuDeviceGetLostFuture(D).id);
    CHECK(wgpuInstanceWaitAny(I, 1, &f, 0) == WGPUWaitStatus_TimedOut && !f.completed);
    double t = now();
    CHECK(wgpuInstanceWaitAny(I, 1, &f, 20000000) == WGPUWaitStatus_TimedOut && now() - t >= 20e6);
    CHECK(!LOST.calls);
    wgpuDeviceDestroy(D);
    CHECK(LOST.calls == 1 && LOST.status == WGPUDeviceLostReason_Destroyed && LOST.made == D);
    CHECK(wgpuInstanceWaitAny(I, 1, &f, UINT64_MAX) == WGPUWaitStatus_Success && f.completed);
    wgpuDevicePoll(D, 1, NULL);
    wgpuDeviceDestroy(D);
    CHECK(LOST.calls == 1);
    CHECK(wgpuDeviceGetLostFuture(D).id != 0);

    // A callback that still waits when everything is given up is called, and nothing stays.
    Heard e = { 0 }, h = { 0 };
    WGPUDevice d = get_device(A, NULL, 0, NULL, &e);
    WGPUQueue q = wgpuDeviceGetQueue(d);
    WGPUBuffer b = new_buffer(d, 64, WGPUBufferUsage_CopyDst | WGPUBufferUsage_MapRead, NULL);
    wgpuBufferMapAsync(b, WGPUMapMode_Read, 0, 64, (WGPUBufferMapCallbackInfo){ .callback = on_map, .userdata1 = &h });
    wgpuDeviceRelease(d);
    wgpuQueueRelease(q);
    CHECK(!h.calls);
    wgpuBufferRelease(b);
    CHECK(h.calls == 1 && !e.calls);
}

int main(int n, char **v) {
    names();
    CHECK(backend_named("metal") == WGPUBackendType_Metal);
    WGPUBackendType which = backend_named(n > 1 ? v[1] : "vulkan");
    instances(which);
    devices(which);
    errors();
    buffers();
    textures();
    shaders();
    compute();
    atomics();
    render();
    labels();
    CHECK(ERRORS.calls == 1, " but %d errors that nobody asked for, the last %s", ERRORS.calls, ERRORS.text);
    // These make devices of their own. With OpenGL the first one can draw nothing after that.
    formats(which);
    no_atomics();
    trusted();
    loss();
    WGPUGlobalReport r;
    wgpuQueueRelease(Q);
    wgpuDeviceRelease(D);
    wgpuAdapterRelease(A);
    wgpuGenerateReport(I, &r);
    CHECK(r.hub.adapters.numAllocated == 0 && r.hub.devices.numAllocated == 0, " but %zu and %zu", r.hub.adapters.numAllocated, r.hub.devices.numAllocated);
    wgpuInstanceRelease(I);
    printf("%d checks, %d wrong\n", CHECKS, WRONG);
    return WRONG != 0;
}
