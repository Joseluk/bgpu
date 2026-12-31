// What the tests share: opening a device, reading a buffer back, checks that count, threads and time.
#include "webgpu/webgpu.h"
#include "webgpu/wgpu.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <psapi.h>
#else
#include <pthread.h>
#include <time.h>
#include <unistd.h>
#endif
#define S(x) (WGPUStringView){ x, WGPU_STRLEN }
#define UNUSED(x) (void)(x)

static int CHECKS, WRONG;
#define CHECK(what, ...) do { \
    CHECKS++; \
    if (!(what)) { WRONG++; printf("%s:%d: not so: %s", __FILE__, __LINE__, #what); printf("" __VA_ARGS__); puts(""); fflush(stdout); } \
} while (0)

static inline double now(void) {
#ifdef _WIN32
    LARGE_INTEGER t, f;
    QueryPerformanceCounter(&t);
    QueryPerformanceFrequency(&f);
    return (double)t.QuadPart * 1e9 / (double)f.QuadPart;
#else
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec * 1e9 + (double)t.tv_nsec;
#endif
}
// The memory that belongs to the program alone, in KiB.
static inline long memory(void) {
#ifdef _WIN32
    PROCESS_MEMORY_COUNTERS_EX m;
    GetProcessMemoryInfo(GetCurrentProcess(), (PROCESS_MEMORY_COUNTERS *)&m, sizeof m);
    return (long)(m.PrivateUsage / 1024);
#else
    long all = 0, resident = 0;
    FILE *f = fopen("/proc/self/statm", "r");
    if (f) { if (fscanf(f, "%ld %ld", &all, &resident) != 2) resident = 0; fclose(f); }
    return resident * (sysconf(_SC_PAGESIZE) / 1024);
#endif
}
#ifdef _WIN32
typedef HANDLE Thread;
#define THREAD(name) static DWORD WINAPI name(void *arg)
#define THREAD_END return 0
static inline Thread start(DWORD (WINAPI *f)(void *), void *arg) { return CreateThread(NULL, 0, f, arg, 0, NULL); }
static inline void join(Thread t) { WaitForSingleObject(t, INFINITE); CloseHandle(t); }
#else
typedef pthread_t Thread;
#define THREAD(name) static void *name(void *arg)
#define THREAD_END return NULL
static inline Thread start(void *(*f)(void *), void *arg) { pthread_t t; pthread_create(&t, NULL, f, arg); return t; }
static inline void join(Thread t) { pthread_join(t, NULL); }
#endif

typedef struct { int calls; int status; int kind; char text[2048]; void *made; } Heard;
static void hear(Heard *h, int status, WGPUStringView m) {
    h->status = status;
    size_t n = m.data ? (m.length == WGPU_STRLEN ? strlen(m.data) : m.length) : 0;
    if (n >= sizeof h->text) n = sizeof h->text - 1;
    if (n) memcpy(h->text, m.data, n);
    h->text[n] = 0;
    // Last, as another thread may wait for it.
    __atomic_add_fetch(&h->calls, 1, __ATOMIC_RELEASE);
}
static void on_adapter(WGPURequestAdapterStatus s, WGPUAdapter a, WGPUStringView m, void *p, void *q) { UNUSED(q); ((Heard *)p)->made = a; hear(p, (int)s, m); }
static void on_device(WGPURequestDeviceStatus s, WGPUDevice d, WGPUStringView m, void *p, void *q) { UNUSED(q); ((Heard *)p)->made = d; hear(p, (int)s, m); }
static void on_map(WGPUMapAsyncStatus s, WGPUStringView m, void *p, void *q) { UNUSED(q); hear(p, (int)s, m); }
static void on_error(WGPUDevice const *d, WGPUErrorType t, WGPUStringView m, void *p, void *q) { UNUSED(q); UNUSED(d); ((Heard *)p)->kind = (int)t; hear(p, 0, m); }

static inline WGPUBackendType backend_named(const char *n) {
    if (!n) return WGPUBackendType_Undefined;
    if (!strcmp(n, "dx12")) return WGPUBackendType_D3D12;
    if (!strcmp(n, "metal")) return WGPUBackendType_Metal;
    if (!strcmp(n, "gl")) return WGPUBackendType_OpenGL;
    return WGPUBackendType_Vulkan;
}
static WGPUAdapter get_adapter(WGPUInstance i, WGPUBackendType which) {
    Heard h = { 0 };
    WGPURequestAdapterOptions o = WGPU_REQUEST_ADAPTER_OPTIONS_INIT;
    o.powerPreference = WGPUPowerPreference_HighPerformance;
    o.backendType = which;
    WGPURequestAdapterCallbackInfo c = { .mode = WGPUCallbackMode_AllowSpontaneous, .callback = on_adapter, .userdata1 = &h };
    wgpuInstanceRequestAdapter(i, &o, c);
    if (!h.made) { printf("no adapter: %s\n", h.text); exit(77); }
    return h.made;
}
// With these features and limits. Errors that no scope has go to `errors`.
static WGPUDevice get_device(WGPUAdapter a, WGPUFeatureName const *features, size_t count, WGPULimits const *limits, Heard *errors) {
    Heard h = { 0 };
    WGPUDeviceDescriptor d = WGPU_DEVICE_DESCRIPTOR_INIT;
    d.requiredFeatures = features;
    d.requiredFeatureCount = count;
    d.requiredLimits = limits;
    d.uncapturedErrorCallbackInfo.callback = on_error;
    d.uncapturedErrorCallbackInfo.userdata1 = errors;
    WGPURequestDeviceCallbackInfo c = { .mode = WGPUCallbackMode_AllowSpontaneous, .callback = on_device, .userdata1 = &h };
    wgpuAdapterRequestDevice(a, &d, c);
    if (!h.made) { printf("no device: %s\n", h.text); exit(1); }
    return h.made;
}
static WGPUBuffer new_buffer(WGPUDevice d, uint64_t size, WGPUBufferUsage usage, void const *data) {
    WGPUBufferDescriptor b = { .size = size, .usage = usage, .mappedAtCreation = data != NULL };
    WGPUBuffer x = wgpuDeviceCreateBuffer(d, &b);
    if (data) { memcpy(wgpuBufferGetMappedRange(x, 0, size), data, size); wgpuBufferUnmap(x); }
    return x;
}
static WGPUShaderModule new_shader(WGPUDevice d, const char *code) {
    WGPUShaderSourceWGSL s = { .chain = { .sType = WGPUSType_ShaderSourceWGSL }, .code = S(code) };
    return wgpuDeviceCreateShaderModule(d, &(WGPUShaderModuleDescriptor){ .nextInChain = &s.chain });
}
static void submit(WGPUDevice d, WGPUQueue q, WGPUCommandEncoder e) {
    UNUSED(d);
    WGPUCommandBuffer c = wgpuCommandEncoderFinish(e, NULL);
    wgpuCommandEncoderRelease(e);
    wgpuQueueSubmit(q, 1, &c);
    wgpuCommandBufferRelease(c);
}
// What a buffer that can be copied from has.
static void read_back(WGPUDevice d, WGPUQueue q, WGPUBuffer from, uint64_t at, uint64_t size, void *to) {
    WGPUBuffer b = new_buffer(d, size, WGPUBufferUsage_CopyDst | WGPUBufferUsage_MapRead, NULL);
    WGPUCommandEncoder e = wgpuDeviceCreateCommandEncoder(d, NULL);
    wgpuCommandEncoderCopyBufferToBuffer(e, from, at, b, 0, size);
    submit(d, q, e);
    Heard h = { 0 };
    WGPUBufferMapCallbackInfo c = { .mode = WGPUCallbackMode_AllowProcessEvents, .callback = on_map, .userdata1 = &h };
    wgpuBufferMapAsync(b, WGPUMapMode_Read, 0, size, c);
    while (!__atomic_load_n(&h.calls, __ATOMIC_ACQUIRE)) wgpuDevicePoll(d, 1, NULL);
    if (h.status == WGPUMapAsyncStatus_Success) memcpy(to, wgpuBufferGetConstMappedRange(b, 0, size), size); else printf("not mapped: %s\n", h.text);
    wgpuBufferUnmap(b);
    wgpuBufferRelease(b);
}
