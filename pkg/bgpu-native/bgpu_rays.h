// Optional bgpu-native extensions: acceleration structures, for shaders with ray queries. Link directly with bgpu-native.
#ifndef BGPU_RAYS_H
#define BGPU_RAYS_H
#include <webgpu/webgpu.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// A bottom level structure, which holds triangles or boxes.
typedef struct BGPUBlasImpl *BGPUBlas;
// A top level structure, which places bottom level ones. Shaders get this one.
typedef struct BGPUTlasImpl *BGPUTlas;

// Bits of the flags of a structure.
enum {
    BGPUAcceleration_AllowUpdate = 0x01,
    BGPUAcceleration_AllowCompaction = 0x02,
    BGPUAcceleration_PreferFastTrace = 0x04,
    BGPUAcceleration_PreferFastBuild = 0x08,
    BGPUAcceleration_LowMemory = 0x10,
    // The triangles come with a transform buffer.
    BGPUAcceleration_UseTransform = 0x20,
    BGPUAcceleration_AllowRayHitVertexReturn = 0x40,
};
// Bits of the flags of triangles and boxes.
enum {
    BGPUGeometry_Opaque = 0x01,
    BGPUGeometry_NoDuplicateAnyHitInvocation = 0x02,
};
// Bits of the flags of an instance.
enum {
    BGPUInstance_FrontFaceCCW = 0x01,
    BGPUInstance_ForceOpaque = 0x02,
    BGPUInstance_ForceNoOpaque = 0x04,
};

typedef struct BGPURayLimits {
    uint32_t maxBlasPrimitiveCount;
    uint32_t maxBlasGeometryCount;
    uint32_t maxTlasInstanceCount;
    uint32_t maxTlasPerShaderStage;
    uint32_t maxBuffersAndAccelerationStructuresPerShaderStage;
} BGPURayLimits;

typedef struct BGPUTrianglesSize {
    WGPUVertexFormat vertexFormat;
    uint32_t vertexCount;
    // WGPUIndexFormat_Undefined, and no count, for triangles without indices.
    WGPUIndexFormat indexFormat;
    uint32_t indexCount;
    uint32_t flags;
} BGPUTrianglesSize;

typedef struct BGPUBoxesSize {
    uint32_t count;
    uint32_t flags;
} BGPUBoxesSize;

// What a structure has room for: lists of triangles or of boxes, but not both.
typedef struct BGPUBlasDescriptor {
    WGPUStringView label;
    uint32_t flags;
    // Not 0 to change what was built, where that is possible, and not to build it from nothing each time. Needs AllowUpdate and the
    // promises below, which nobody checks. They are about builds that have the same counts, one after another.
    uint32_t preferUpdate;
    // Not 0 if each triangle and box stays active, or stays inactive, as those with NaN are.
    uint32_t stablePrimitiveActivity;
    // Not 0 if the values in the index buffers stay the same. Triangles without indices don't need it.
    uint32_t stableIndices;
    size_t trianglesCount;
    const BGPUTrianglesSize *triangles;
    size_t boxesCount;
    const BGPUBoxesSize *boxes;
} BGPUBlasDescriptor;

typedef struct BGPUTlasDescriptor {
    WGPUStringView label;
    uint32_t flags;
    // Without effect so far.
    uint32_t preferUpdate;
    uint32_t maxInstances;
} BGPUTlasDescriptor;

typedef struct BGPUTriangles {
    BGPUTrianglesSize size;
    WGPUBuffer vertexBuffer;
    uint64_t vertexStride;
    uint32_t firstVertex;
    uint32_t firstIndex;
    // May be NULL.
    WGPUBuffer indexBuffer;
    // Three rows of four floats that move the triangles, or NULL.
    WGPUBuffer transformBuffer;
    uint64_t transformBufferOffset;
} BGPUTriangles;

// Each box is six floats: its least corner and its greatest.
typedef struct BGPUBoxes {
    BGPUBoxesSize size;
    WGPUBuffer buffer;
    uint64_t stride;
    uint32_t offset;
} BGPUBoxes;

// The lists match those that the structure was made with, and none has more than it has there.
typedef struct BGPUBlasBuild {
    BGPUBlas blas;
    size_t trianglesCount;
    const BGPUTriangles *triangles;
    size_t boxesCount;
    const BGPUBoxes *boxes;
} BGPUBlasBuild;

typedef struct BGPUInstance {
    // NULL leaves this one out.
    BGPUBlas blas;
    // Three rows of four.
    float transform[12];
    // 24 bits that shaders see.
    uint32_t customData;
    // A ray whose mask has none of these 8 bits passes by.
    uint32_t mask;
    uint32_t flags;
} BGPUInstance;

typedef struct BGPUTlasBuild {
    BGPUTlas tlas;
    size_t instanceCount;
    const BGPUInstance *instances;
} BGPUTlasBuild;

typedef struct BGPUTlasLayout {
    uint32_t binding;
    // Not 0 for shaders that ask for the corners of what was hit.
    uint32_t vertexReturn;
    WGPUShaderStage visibility;
} BGPUTlasLayout;

typedef struct BGPUTlasBinding {
    uint32_t binding;
    BGPUTlas tlas;
} BGPUTlasBinding;

// Include WGPUNativeFeature_RayQuery in requiredFeatures to get all five adapter limits.
// To also read hit triangle vertices, check support and use this request instead of wgpuAdapterRequestDevice.
// The callback and returned future work as in wgpuAdapterRequestDevice. RayQuery is still required.
WGPUBool bgpu_native_ray_has_vertex_return(WGPUAdapter adapter);
WGPUFuture bgpu_native_ray_request_device_with_vertex_return(WGPUAdapter adapter, const WGPUDeviceDescriptor *descriptor, WGPURequestDeviceCallbackInfo callbackInfo);
void bgpu_native_ray_limits(WGPUAdapter adapter, BGPURayLimits *limits);

// As wgpuDeviceCreateBuffer, with BLAS input enabled in addition to the WebGPU usages in the descriptor.
// Those usages may be None. Only they appear in wgpuBufferGetUsage. Release with wgpuBufferRelease.
WGPUBuffer bgpu_native_ray_blas_input(WGPUDevice device, const WGPUBufferDescriptor *descriptor);

// Lists may be NULL only when their counts are zero. Release each returned structure once.
BGPUBlas bgpu_native_ray_blas(WGPUDevice device, const BGPUBlasDescriptor *descriptor);
BGPUTlas bgpu_native_ray_tlas(WGPUDevice device, const BGPUTlasDescriptor *descriptor);
void bgpu_native_ray_blas_release(BGPUBlas blas);
void bgpu_native_ray_tlas_release(BGPUTlas tlas);

// Builds the bottom level structures and then the top level ones, so both can be in one call.
void bgpu_native_ray_build(WGPUCommandEncoder encoder, size_t blasCount, const BGPUBlasBuild *blases, size_t tlasCount, const BGPUTlasBuild *tlases);

// Asks how small a structure can be. It was made with AllowCompaction, and its build was submitted.
void bgpu_native_ray_prepare_compaction(BGPUBlas blas);
// Gives a smaller copy, which cannot be built again, or NULL as long as the answer is not there: poll the device. The first one stays.
BGPUBlas bgpu_native_ray_compact(BGPUBlas blas);

// Those of WebGPU, with acceleration structures beside the entries of the descriptor.
WGPUBindGroupLayout bgpu_native_ray_bind_group_layout(WGPUDevice device, const WGPUBindGroupLayoutDescriptor *descriptor, size_t count, const BGPUTlasLayout *layouts);
WGPUBindGroup bgpu_native_ray_bind_group(WGPUDevice device, const WGPUBindGroupDescriptor *descriptor, size_t count, const BGPUTlasBinding *bindings);

#ifdef __cplusplus
}
#endif
#endif
