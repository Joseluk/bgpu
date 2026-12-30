// Optional device features for bgpu-native. Link these functions directly.
#ifndef BGPU_OPTIONS_H
#define BGPU_OPTIONS_H
#include <webgpu/webgpu.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// These values belong only to bgpu_native_has_option and bgpu_native_request_device.
typedef uint32_t BGPUDeviceOption;
// Read the vertices of a hit triangle. Include WGPUNativeFeature_RayQuery in requiredFeatures.
#define BGPUDeviceOption_RayHitVertexReturn ((BGPUDeviceOption)1)
// Take GPU memory in small blocks. This suits programs with few resources, and can make creating
// many of them slower. Every adapter has it. Vulkan and Direct3D 12 use it, and others ignore it.
#define BGPUDeviceOption_LowMemory ((BGPUDeviceOption)2)
// Mesh shaders, for the functions of bgpu_mesh.h. The device also gets all limits of the adapter that
// bgpu_native_mesh_limits reports.
#define BGPUDeviceOption_MeshShader ((BGPUDeviceOption)3)
// SPIR-V that goes to the driver without validation, for bgpu_spirv.h, which says what the program guarantees.
// Only Vulkan adapters have it.
#define BGPUDeviceOption_TrustedSpirV ((BGPUDeviceOption)4)

WGPUBool bgpu_native_has_option(WGPUAdapter adapter, BGPUDeviceOption option);

// As wgpuAdapterRequestDevice, with additional options. With zero options the calls are equivalent.
// A nonempty list must be non-NULL. Unknown, unsupported or repeated options and missing dependencies
// produce WGPURequestDeviceStatus_Error through the callback.
WGPUFuture bgpu_native_request_device(WGPUAdapter adapter, const WGPUDeviceDescriptor *descriptor,
    size_t optionCount, const BGPUDeviceOption *options, WGPURequestDeviceCallbackInfo callbackInfo);

#ifdef __cplusplus
}
#endif
#endif
