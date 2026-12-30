// Optional bgpu-native extensions: mesh shaders. Link directly with bgpu-native.
#ifndef BGPU_MESH_H
#define BGPU_MESH_H
#include <webgpu/webgpu.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Mesh shaders need BGPUDeviceOption_MeshShader from bgpu_options.h. Check it with bgpu_native_has_option and
// pass it to bgpu_native_request_device. On a device without it, every function here except
// bgpu_native_mesh_limits reports a validation error, and those that create something return NULL.

// Stages for bgpu_native_mesh_bind_group_layout. They are not values of WGPUShaderStage.
typedef uint32_t BGPUMeshVisibility;
#define BGPUMeshVisibility_Task ((BGPUMeshVisibility)1)
#define BGPUMeshVisibility_Mesh ((BGPUMeshVisibility)2)

typedef struct BGPUMeshLimits {
    uint32_t maxTaskWorkgroupTotalCount;
    uint32_t maxTaskWorkgroupsPerDimension;
    uint32_t maxTaskInvocationsPerWorkgroup;
    uint32_t maxTaskInvocationsPerDimension;
    uint32_t maxTaskPayloadSize;
    uint32_t maxMeshWorkgroupTotalCount;
    uint32_t maxMeshWorkgroupsPerDimension;
    uint32_t maxMeshInvocationsPerWorkgroup;
    uint32_t maxMeshInvocationsPerDimension;
    uint32_t maxMeshOutputVertices;
    uint32_t maxMeshOutputPrimitives;
    uint32_t maxMeshOutputLayers;
} BGPUMeshLimits;

// The stages in place of the vertex shader. Each has a module, an entry point and constants, like a compute stage.
typedef struct BGPUMeshStages {
    WGPUComputeState mesh;
    // May be NULL.
    const WGPUComputeState *task;
} BGPUMeshStages;

// Reports the limits of the adapter for mesh shaders. A device with the option gets all of them, because
// WGPULimits has no fields to request them. Only meaningful if the adapter has the option.
void bgpu_native_mesh_limits(WGPUAdapter adapter, BGPUMeshLimits *limits);

// Creates a bind group layout with entries that task and mesh shaders can see.
// `stages` has one value for each entry of the descriptor, in addition to the visibility of that entry.
// The device reports a validation error for a missing descriptor or list and for an unknown stage. The
// function then returns NULL. A pipeline without a layout derives one, and does not need this function.
WGPUBindGroupLayout bgpu_native_mesh_bind_group_layout(WGPUDevice device, const WGPUBindGroupLayoutDescriptor *descriptor, const BGPUMeshVisibility *stages);

// Creates a render pipeline with these stages. descriptor->vertex is ignored, and the rest is as for
// wgpuDeviceCreateRenderPipeline. The device reports a validation error for a missing descriptor, mesh
// stage, module or list of constants. The function then returns NULL.
WGPURenderPipeline bgpu_native_mesh_pipeline(WGPUDevice device, const WGPURenderPipelineDescriptor *descriptor, const BGPUMeshStages *stages);

// Starts x * y * z workgroups of the task shader, or of the mesh shader if the pipeline has no task shader.
// The pipeline of the pass must come from bgpu_native_mesh_pipeline, and ordinary draws cannot use it.
void bgpu_native_mesh_draw(WGPURenderPassEncoder encoder, uint32_t x, uint32_t y, uint32_t z);
// Reads x, y and z of `count` draws from the buffer, as three uint32_t for each draw without gaps.
// The buffer needs WGPUBufferUsage_Indirect.
void bgpu_native_mesh_draw_indirect(WGPURenderPassEncoder encoder, WGPUBuffer buffer, uint64_t offset, uint32_t count);
// Also reads the number of draws, from a uint32_t in countBuffer. There are never more than maxCount.
// Both buffers need WGPUBufferUsage_Indirect, and the device WGPUNativeFeature_MultiDrawIndirectCount.
void bgpu_native_mesh_draw_indirect_count(WGPURenderPassEncoder encoder, WGPUBuffer buffer, uint64_t offset, WGPUBuffer countBuffer, uint64_t countOffset, uint32_t maxCount);

#ifdef __cplusplus
}
#endif
#endif
