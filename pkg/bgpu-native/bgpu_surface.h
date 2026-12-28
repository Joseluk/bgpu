// Optional bgpu-native extensions: the color spaces of a surface. Link directly with bgpu-native.
#ifndef BGPU_SURFACE_H
#define BGPU_SURFACE_H
#include <webgpu/webgpu.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Color spaces, one bit each, so that a surface can report several.
enum {
    // The one of WGPUSurfaceColorManagement, or the default that WebGPU has for the format.
    BGPUColorSpace_Auto = 0x00,
    BGPUColorSpace_Srgb = 0x01,
    // Linear, with the colors of sRGB. 1.0 is standard white, and higher values are HDR.
    BGPUColorSpace_ExtendedSrgbLinear = 0x02,
    BGPUColorSpace_DisplayP3 = 0x04,
    // HDR10.
    BGPUColorSpace_Bt2100Pq = 0x08,
    BGPUColorSpace_Bt2100Hlg = 0x10,
    BGPUColorSpace_ExtendedSrgb = 0x20,
    BGPUColorSpace_ExtendedDisplayP3 = 0x40,
    // The system does not interpret the values.
    BGPUColorSpace_PassThrough = 0x80,
};

// Returns the bits of all color spaces in which the surface can show this format on the adapter.
// Returns 0 for an unknown format and for a format that the surface does not support.
uint32_t bgpu_native_surface_color_spaces(WGPUSurface surface, WGPUAdapter adapter, WGPUTextureFormat format);
// Like wgpuSurfaceConfigure, with a single color space, or BGPUColorSpace_Auto for the same as wgpuSurfaceConfigure.
// The device reports a validation error, and the surface keeps its configuration, if the surface cannot show the
// format in the color space, if colorSpace is not one of the values above, or if colorSpace is not
// BGPUColorSpace_Auto and the chain of config also has a WGPUSurfaceColorManagement.
void bgpu_native_surface_configure(WGPUSurface surface, const WGPUSurfaceConfiguration *config, uint32_t colorSpace);

#ifdef __cplusplus
}
#endif
#endif
