// Optional bgpu-native extensions. Link directly with bgpu-native.
#ifndef BGPU_METAL_H
#define BGPU_METAL_H
#include <webgpu/webgpu.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct BGPUMetalArchiveImpl *BGPUMetalArchive;
typedef struct BGPUMetalLibrary {
    uint64_t hash;
    const void *data;
    size_t size;
} BGPUMetalLibrary;

typedef struct BGPUMetalPipelineOptions {
    BGPUMetalArchive archive;
    uint32_t addToCache;
    uint32_t failOnBinaryArchiveMiss;
    uint32_t supportIndirectCommandBuffers;
    // Optional. A strict miss sets this to 1 and returns NULL. The label is descriptor->label.
    uint32_t *miss;
} BGPUMetalPipelineOptions;

// Strings are valid only during the callback, once per stage in pipeline order.
typedef void (*BGPUMetalSource)(uint64_t hash, WGPUStringView text, WGPUStringView entryPoint, void *userdata);

// Request WGPUNativeFeature_PipelineCache. A NULL path.data starts an empty archive.
BGPUMetalArchive bgpu_native_metal_archive(WGPUDevice device, WGPUStringView path, uint32_t fallback);
uint32_t bgpu_native_metal_serialize(BGPUMetalArchive archive, WGPUStringView path);
void bgpu_native_metal_release(BGPUMetalArchive archive);

// Trusted bytes. Returns 1 on success. A zero count clears the device table.
uint32_t bgpu_native_metal_libraries(WGPUDevice device, const BGPUMetalLibrary *entries, size_t count);

// These return the number of sources and do not build a pipeline.
size_t bgpu_native_metal_compute_msl(WGPUDevice, const WGPUComputePipelineDescriptor *, BGPUMetalSource, void *);
size_t bgpu_native_metal_render_msl(WGPUDevice, const WGPURenderPipelineDescriptor *, BGPUMetalSource, void *);

// The handles are ordinary WebGPU pipelines. Release them as usual.
WGPUComputePipeline bgpu_native_metal_compute(WGPUDevice, const WGPUComputePipelineDescriptor *, const BGPUMetalPipelineOptions *);
WGPURenderPipeline bgpu_native_metal_render(WGPUDevice, const WGPURenderPipelineDescriptor *, const BGPUMetalPipelineOptions *);

#ifdef __cplusplus
}
#endif
#endif
