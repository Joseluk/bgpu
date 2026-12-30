// Optional bgpu-native extensions: storage textures for atomics. Link directly with bgpu-native.
#ifndef BGPU_ATOMIC_H
#define BGPU_ATOMIC_H
#include <webgpu/webgpu.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Formats for the functions here. They are not values of WGPUTextureFormat.
typedef uint32_t BGPUAtomicFormat;
#define BGPUAtomicFormat_R32Uint ((BGPUAtomicFormat)1)
#define BGPUAtomicFormat_R32Sint ((BGPUAtomicFormat)2)
// webgpu.h has no such format, so wgpuTextureGetFormat returns WGPUTextureFormat_Undefined for it.
#define BGPUAtomicFormat_R64Uint ((BGPUAtomicFormat)3)

// Whether shaders can use atomics on textures of this format on the adapter. False for an unknown format.
// The device still has to request WGPUNativeFeature_TextureAtomic. For R64Uint it also needs
// WGPUNativeFeature_TextureInt64Atomic, and WGPUNativeFeature_ShaderInt64 for the values in the shader.
WGPUBool bgpu_native_atomic_has_format(WGPUAdapter adapter, BGPUAtomicFormat format);

// Creates a texture that a shader can declare as texture_storage_2d<r32uint, atomic>.
// Set the format of the descriptor to WGPUTextureFormat_Undefined, and include
// WGPUTextureUsage_StorageBinding in its usage. wgpuTextureGetUsage returns the usages of the descriptor.
// The device reports a validation error for a missing descriptor, feature or usage, an unknown format,
// and a format in the descriptor. The function then returns NULL.
WGPUTexture bgpu_native_atomic_texture(WGPUDevice device, const WGPUTextureDescriptor *descriptor, BGPUAtomicFormat format);

typedef struct BGPUAtomicLayout {
    uint32_t binding;
    BGPUAtomicFormat format;
    WGPUShaderStage visibility;
    // WGPUTextureViewDimension_Undefined is 2D.
    WGPUTextureViewDimension viewDimension;
} BGPUAtomicLayout;

// Creates a layout with the entries of the descriptor and `count` atomic textures. Create its groups with
// wgpuDeviceCreateBindGroup, with ordinary texture views.
// The device reports a validation error for a missing descriptor or list, and for an unknown format,
// visibility or view dimension. The function then returns NULL.
WGPUBindGroupLayout bgpu_native_atomic_bind_group_layout(WGPUDevice device, const WGPUBindGroupLayoutDescriptor *descriptor, size_t count, const BGPUAtomicLayout *layouts);

#ifdef __cplusplus
}
#endif
#endif
