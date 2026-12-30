// Optional bgpu-native extension: trusted SPIR-V. Link directly with bgpu-native.
#ifndef BGPU_SPIRV_H
#define BGPU_SPIRV_H
#include <webgpu/webgpu.h>
#include <webgpu/wgpu.h>

#ifdef __cplusplus
extern "C" {
#endif

// Creates a shader module from SPIR-V that you trust. The Vulkan driver gets the words unchanged.
// bgpu does not validate them and adds no checks to the shader. Undefined behavior of a wrong module can
// crash the driver or read and write memory that is not its own. NEVER use this for SPIR-V that came from
// somebody else.
//
// You guarantee that the module
// - is valid SPIR-V for the Vulkan version, features and limits of the device,
// - has its entry points in the stages that pipelines use them for,
// - matches the pipeline's layout, vertex buffers and targets, and the other stages beside it,
// - reads and writes only inside its buffers, textures and arrays,
// - reads no variable before it writes it, including workgroup memory, and
// - ends.
//
// This needs BGPUDeviceOption_TrustedSpirV from bgpu_options.h. Check it with bgpu_native_has_option and pass
// it to bgpu_native_request_device. Only Vulkan adapters have it.
//
// bgpu reads the names of the entry points. For that it checks the header, the length of every instruction
// and the end of every name. That is not SPIR-V validation.
//
// The device reports a validation error if it does not have the option, if the descriptor or its words are
// missing, or if one of those checks fails. The function then returns NULL.
// Creating a pipeline with the module fails without a pipeline layout, without an entry point of that name,
// and with constants, because bgpu does not know what else is in the module. Specialization constants keep
// their defaults.
//
// wgpuDeviceCreateShaderModule and wgpuDeviceCreateShaderModuleSpirV always read and validate their shaders,
// also on a device with this option.
WGPUShaderModule bgpu_native_spirv_trusted_module(WGPUDevice device, const WGPUShaderModuleDescriptorSpirV *descriptor);

#ifdef __cplusplus
}
#endif
#endif
