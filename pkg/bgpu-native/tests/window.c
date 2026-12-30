// Shows frames in a window, with the functions of surfaces. `window [vulkan|dx12|gl]`. The window is Win32's, or Xlib's elsewhere.
#include "common.h"
#include "../bgpu_surface.h"
#ifndef _WIN32
#include <X11/Xlib.h>
#endif

int main(int n, char **v) {
#ifdef _WIN32
    HINSTANCE self = GetModuleHandleA(NULL);
    WNDCLASSA c = { .lpfnWndProc = DefWindowProcA, .hInstance = self, .lpszClassName = "bgpu-native" };
    RegisterClassA(&c);
    HWND w = CreateWindowExA(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, "bgpu-native", "bgpu-native", WS_POPUP, 0, 0, 320, 200, NULL, NULL, self, NULL);
    ShowWindow(w, SW_SHOWNOACTIVATE);
    WGPUSurfaceSourceWindowsHWND from = { .chain = { .sType = WGPUSType_SurfaceSourceWindowsHWND }, .hinstance = self, .hwnd = w };
#else
    Display *x = XOpenDisplay(NULL);
    if (!x) { puts("no display"); return 77; }
    Window w = XCreateSimpleWindow(x, DefaultRootWindow(x), 0, 0, 320, 200, 0, 0, 0);
    XMapWindow(x, w);
    XSync(x, False);
    WGPUSurfaceSourceXlibWindow from = { .chain = { .sType = WGPUSType_SurfaceSourceXlibWindow }, .display = x, .window = w };
#endif
    WGPUInstanceExtras ix = { .chain = { .sType = (WGPUSType)WGPUSType_InstanceExtras }, .flags = WGPUInstanceFlag_Default };
#ifndef _WIN32
    ix.displayHandle.type = WGPUNativeDisplayHandleType_Xlib;
    ix.displayHandle.data.xlib.display = x;
#endif
    WGPUInstance i = wgpuCreateInstance(&(WGPUInstanceDescriptor){ .nextInChain = &ix.chain });
    WGPUSurface s = wgpuInstanceCreateSurface(i, &(WGPUSurfaceDescriptor){ .nextInChain = &from.chain });
    CHECK(s != NULL);
    if (!s) return 1;
    wgpuSurfaceAddRef(s);
    wgpuSurfaceRelease(s);
    wgpuSurfaceSetLabel(s, S("a surface"));
    Heard h = { 0 }, errors = { 0 };
    WGPURequestAdapterOptions o = { .compatibleSurface = s, .backendType = backend_named(n > 1 ? v[1] : "vulkan") };
    wgpuInstanceRequestAdapter(i, &o, (WGPURequestAdapterCallbackInfo){ .callback = on_adapter, .userdata1 = &h });
    if (!h.made) { printf("no adapter: %s\n", h.text); return 77; }
    WGPUAdapter a = h.made;
    WGPUDevice d = get_device(a, NULL, 0, NULL, &errors);
    WGPUQueue q = wgpuDeviceGetQueue(d);

    WGPUSurfaceCapabilities can = WGPU_SURFACE_CAPABILITIES_INIT;
    CHECK(wgpuSurfaceGetCapabilities(s, a, &can) == WGPUStatus_Success);
    CHECK(can.formatCount > 0 && can.presentModeCount > 0 && can.alphaModeCount > 0 && (can.usages & WGPUTextureUsage_RenderAttachment) && can.usages >> 6 == 0, " but usages %llx", (unsigned long long)can.usages);
    int has_fifo = 0;
    for (size_t k = 0; k < can.presentModeCount; k++) has_fifo |= can.presentModes[k] == WGPUPresentMode_Fifo;
    CHECK(has_fifo);
    WGPUTextureFormat format = can.formats[0];
    wgpuSurfaceCapabilitiesFreeMembers(can);

    // Nothing is configured yet.
    WGPUSurfaceTexture t = WGPU_SURFACE_TEXTURE_INIT;
    wgpuSurfaceGetCurrentTexture(s, &t);
    CHECK(!t.texture && t.status == WGPUSurfaceGetCurrentTextureStatus_Error);
    CHECK(wgpuSurfacePresent(s) == WGPUStatus_Error);

    WGPUSurfaceConfigurationExtras cx = { .chain = { .sType = (WGPUSType)WGPUSType_SurfaceConfigurationExtras }, .desiredMaximumFrameLatency = 1 };
    WGPUSurfaceConfiguration config = { .nextInChain = &cx.chain, .device = d, .format = format, .usage = WGPUTextureUsage_RenderAttachment, .width = 320, .height = 200, .presentMode = WGPUPresentMode_Fifo };
    wgpuSurfaceConfigure(s, &config);
    int shown = 0;
    WGPUTextureView kept = NULL;
    for (int k = 0; k < 12; k++) {
        if (k == 6) {
            config.width = 160;
            // Keep the Vulkan swapchain extent in sync with the window.
#ifdef _WIN32
            CHECK(SetWindowPos(w, NULL, 0, 0, config.width, config.height, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE));
#else
            XResizeWindow(x, w, config.width, config.height);
            XSync(x, False);
#endif
            wgpuSurfaceConfigure(s, &config);
        }
        t = (WGPUSurfaceTexture)WGPU_SURFACE_TEXTURE_INIT;
        wgpuSurfaceGetCurrentTexture(s, &t);
        if (t.status == WGPUSurfaceGetCurrentTextureStatus_Outdated) { wgpuSurfaceConfigure(s, &config); continue; }
        CHECK(t.texture && (t.status == WGPUSurfaceGetCurrentTextureStatus_SuccessOptimal || t.status == WGPUSurfaceGetCurrentTextureStatus_SuccessSuboptimal), " but %d", (int)t.status);
        if (!t.texture) continue;
        CHECK(wgpuTextureGetHeight(t.texture) == 200 && wgpuTextureGetFormat(t.texture) == format);
        WGPUTextureView view = wgpuTextureCreateView(t.texture, NULL);
        WGPURenderPassColorAttachment ca = WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;
        ca.view = view;
        ca.loadOp = WGPULoadOp_Clear;
        ca.storeOp = WGPUStoreOp_Store;
        ca.clearValue = (WGPUColor){ k / 12.0, 0, 0, 1 };
        WGPUCommandEncoder e = wgpuDeviceCreateCommandEncoder(d, NULL);
        WGPURenderPassEncoder r = wgpuCommandEncoderBeginRenderPass(e, &(WGPURenderPassDescriptor){ .colorAttachmentCount = 1, .colorAttachments = &ca });
        wgpuRenderPassEncoderEnd(r);
        wgpuRenderPassEncoderRelease(r);
        submit(d, q, e);
        if (k == 5) kept = wgpuTextureCreateView(t.texture, NULL);
        // Every other view is still held when its frame is shown.
        if (k % 2 == 0) wgpuTextureViewRelease(view);
        // One frame is given up and not shown. Vulkan only has it back when the surface is configured again, which is next.
        if (k != 5) { CHECK(wgpuSurfacePresent(s) == WGPUStatus_Success); shown++; }
        if (k % 2 != 0) wgpuTextureViewRelease(view);
        wgpuTextureRelease(t.texture);
    }
    CHECK(shown >= 9, " but %d", shown);
    if (kept) wgpuTextureViewRelease(kept);
    CHECK(errors.calls == 0, " but %s", errors.text);
    // sRGB is what every surface has. Of a color space that there is not, the device hears.
    WGPUSurfaceColorManagement colors = { .chain = { .sType = WGPUSType_SurfaceColorManagement }, .colorSpace = WGPUPredefinedColorSpace_SRGB, .toneMappingMode = WGPUToneMappingMode_Standard };
    cx.chain.next = &colors.chain;
    wgpuSurfaceConfigure(s, &config);
    CHECK(errors.calls == 0, " but %s", errors.text);
    colors.colorSpace = (WGPUPredefinedColorSpace)99;
    wgpuSurfaceConfigure(s, &config);
    CHECK(errors.calls == 1 && errors.kind == WGPUErrorType_Validation && strstr(errors.text, "color space 99"), " but %d errors: %s", errors.calls, errors.text);
    // Nor is the bit that bgpu has for atomics a usage of webgpu.h.
    colors.colorSpace = WGPUPredefinedColorSpace_SRGB;
    config.usage |= 0x10000;
    wgpuSurfaceConfigure(s, &config);
    CHECK(errors.calls == 2 && errors.kind == WGPUErrorType_Validation && strstr(errors.text, "unknown texture usage"), " but %d errors: %s", errors.calls, errors.text);
    config.usage = WGPUTextureUsage_RenderAttachment;
    cx.chain.next = NULL;
    errors = (Heard){ 0 };
    // Reverse the chain. Extended Display P3 is not offered on Win32 or X11.
    Heard wrongs = { 0 };
    WGPUDevice d2 = get_device(a, NULL, 0, NULL, &wrongs);
    colors.chain.next = &cx.chain;
    colors.colorSpace = WGPUPredefinedColorSpace_DisplayP3;
    colors.toneMappingMode = WGPUToneMappingMode_Extended;
    config.nextInChain = &colors.chain;
    config.device = d2;
    wgpuSurfaceConfigure(s, &config);
    CHECK(wrongs.calls == 1 && wrongs.kind == WGPUErrorType_Validation && strstr(wrongs.text, "color space"), " but %d errors: %s", wrongs.calls, wrongs.text);
    // The first device must still be able to present.
    t = (WGPUSurfaceTexture)WGPU_SURFACE_TEXTURE_INIT;
    wgpuSurfaceGetCurrentTexture(s, &t);
    CHECK(t.texture != NULL, " but status %d", (int)t.status);
    if (t.texture) {
        CHECK(wgpuSurfacePresent(s) == WGPUStatus_Success);
        wgpuTextureRelease(t.texture);
    }
    CHECK(errors.calls == 0 && wrongs.calls == 1, " but %s %s", errors.text, wrongs.text);
    wrongs = (Heard){ 0 };
    config.device = d;
    config.nextInChain = &cx.chain;
    // Each format of the surface can be shown in the color spaces that it has, and in no other. 0x100 is no color space.
    CHECK(!wgpuGetProcAddress(S("bgpu_native_surface_color_spaces")) && !wgpuGetProcAddress(S("bgpu_native_surface_configure")));
    CHECK(bgpu_native_surface_color_spaces(s, a, WGPUTextureFormat_Stencil8) == 0 && bgpu_native_surface_color_spaces(s, a, (WGPUTextureFormat)0x7000) == 0);
    can = (WGPUSurfaceCapabilities)WGPU_SURFACE_CAPABILITIES_INIT;
    wgpuSurfaceGetCapabilities(s, a, &can);
    for (size_t k = 0; k < can.formatCount; k++) {
        config.format = can.formats[k];
        uint32_t spaces = bgpu_native_surface_color_spaces(s, a, config.format);
        CHECK(spaces != 0 && spaces < 0x100, " but %x for format %d", spaces, (int)config.format);
        for (uint32_t space = 1; space <= 0x100; space *= 2) {
            int is_there = (spaces & space) != 0;
            errors = (Heard){ 0 };
            bgpu_native_surface_configure(s, &config, space);
            CHECK(is_there ? errors.calls == 0 : errors.calls == 1 && errors.kind == WGPUErrorType_Validation, " but %d errors for %u of %u with format %d: %s", errors.calls, space, spaces, (int)config.format, errors.text);
        }
    }
    wgpuSurfaceCapabilitiesFreeMembers(can);
    config.format = format;
    // Not two at once, and not one from here and one from webgpu.h.
    errors = (Heard){ 0 };
    bgpu_native_surface_configure(s, &config, BGPUColorSpace_Srgb | BGPUColorSpace_ExtendedSrgbLinear);
    CHECK(errors.calls == 1 && strstr(errors.text, "color space 3"), " but %s", errors.text);
    errors = (Heard){ 0 };
    colors = (WGPUSurfaceColorManagement){ .chain = { .next = &cx.chain, .sType = WGPUSType_SurfaceColorManagement }, .colorSpace = WGPUPredefinedColorSpace_SRGB, .toneMappingMode = WGPUToneMappingMode_Standard };
    config.nextInChain = &colors.chain;
    bgpu_native_surface_configure(s, &config, BGPUColorSpace_Srgb);
    CHECK(errors.calls == 1 && strstr(errors.text, "twice"), " but %s", errors.text);
    errors = (Heard){ 0 };
    bgpu_native_surface_configure(s, &config, BGPUColorSpace_Auto);
    CHECK(errors.calls == 0, " but %s", errors.text);
    config.nextInChain = &cx.chain;
    // After one that the surface does not have, it still shows frames as it was configured before.
    uint32_t missing = ~bgpu_native_surface_color_spaces(s, a, format) & 0xff;
    missing &= ~missing + 1;
    if (missing) {
        config.height = 100;
        bgpu_native_surface_configure(s, &config, missing);
        CHECK(errors.calls == 1 && errors.kind == WGPUErrorType_Validation, " but %d errors: %s", errors.calls, errors.text);
        config.height = 200;
        t = (WGPUSurfaceTexture)WGPU_SURFACE_TEXTURE_INIT;
        wgpuSurfaceGetCurrentTexture(s, &t);
        CHECK(t.texture && wgpuTextureGetHeight(t.texture) == 200, " but status %d", (int)t.status);
        if (t.texture) {
            CHECK(wgpuSurfacePresent(s) == WGPUStatus_Success);
            wgpuTextureRelease(t.texture);
        }
        CHECK(errors.calls == 1, " but %s", errors.text);
    }
    errors = (Heard){ 0 };
    colors.colorSpace = WGPUPredefinedColorSpace_DisplayP3;
    colors.toneMappingMode = WGPUToneMappingMode_Extended;
    // Destroy a frame after acquisition so that presentation itself fails.
    config.width = 320;
#ifdef _WIN32
    CHECK(SetWindowPos(w, NULL, 0, 0, config.width, config.height, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE));
#else
    XResizeWindow(x, w, config.width, config.height);
    XSync(x, False);
#endif
    wgpuSurfaceConfigure(s, &config);
    t = (WGPUSurfaceTexture)WGPU_SURFACE_TEXTURE_INIT;
    wgpuSurfaceGetCurrentTexture(s, &t);
    CHECK(t.texture != NULL, " but status %d", (int)t.status);
    if (t.texture) {
        wgpuTextureDestroy(t.texture);
        CHECK(wgpuSurfacePresent(s) == WGPUStatus_Error);
        CHECK(errors.calls == 1 && errors.kind == WGPUErrorType_Validation, " but %s", errors.text);
        CHECK(wgpuSurfacePresent(s) == WGPUStatus_Error);
        wgpuTextureRelease(t.texture);
    }
    WGPUGlobalReport r;
    wgpuGenerateReport(i, &r);
    CHECK(r.surfaces.numAllocated == 1);
    // Unconfigure with a frame outstanding. Its view outlives even the surface.
    config.width = 320;
    wgpuSurfaceConfigure(s, &config);
    t = (WGPUSurfaceTexture)WGPU_SURFACE_TEXTURE_INIT;
    wgpuSurfaceGetCurrentTexture(s, &t);
    CHECK(t.texture != NULL);
    if (!t.texture) return 1;
    WGPUTextureView last = wgpuTextureCreateView(t.texture, NULL);
    CHECK(last != NULL);
    wgpuSurfaceUnconfigure(s);
    wgpuTextureRelease(t.texture);
    wgpuSurfaceGetCurrentTexture(s, &t);
    CHECK(!t.texture && t.status == WGPUSurfaceGetCurrentTextureStatus_Error);
    // The window is free again: another surface of it can be configured, with another device.
    WGPUSurface other = wgpuInstanceCreateSurface(i, &(WGPUSurfaceDescriptor){ .nextInChain = &from.chain });
    config.device = d2;
    config.width = 320;
    // A failed first configuration must leave the surface without a device.
    config.nextInChain = &colors.chain;
    wgpuSurfaceConfigure(other, &config);
    CHECK(wrongs.calls == 1 && wrongs.kind == WGPUErrorType_Validation && strstr(wrongs.text, "color space"), " but %d errors: %s", wrongs.calls, wrongs.text);
    t = (WGPUSurfaceTexture)WGPU_SURFACE_TEXTURE_INIT;
    wgpuSurfaceGetCurrentTexture(other, &t);
    CHECK(!t.texture && t.status == WGPUSurfaceGetCurrentTextureStatus_Error);
    wrongs = (Heard){ 0 };
    config.nextInChain = &cx.chain;
    wgpuSurfaceConfigure(other, &config);
    CHECK(wrongs.calls == 0, " but %s", wrongs.text);
    wgpuSurfaceRelease(other);
    wgpuDeviceRelease(d2);
    wgpuSurfaceRelease(s);
    wgpuTextureViewRelease(last);
    wgpuDevicePoll(d, 1, NULL);
    CHECK(errors.calls == 1, " but %s", errors.text);
    wgpuGenerateReport(i, &r);
    CHECK(r.surfaces.numAllocated == 0);
    CHECK(r.hub.textureViews.numKeptFromUser == 0);
    wgpuQueueRelease(q);
    wgpuDeviceRelease(d);
    wgpuAdapterRelease(a);
    wgpuInstanceRelease(i);
#ifndef _WIN32
    XCloseDisplay(x);
#endif
    printf("%d frames, %d checks, %d wrong\n", shown, CHECKS, WRONG);
    return WRONG != 0;
}
