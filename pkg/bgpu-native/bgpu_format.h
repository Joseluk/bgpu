// Optional bgpu-native extensions: what an adapter can do with a texture format. Link directly with bgpu-native.
#ifndef BGPU_FORMAT_H
#define BGPU_FORMAT_H
#include <webgpu/webgpu.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Bits of the flags of a format.
enum {
    BGPUFormat_Filterable = 0x001,
    BGPUFormat_MultisampleX2 = 0x002,
    BGPUFormat_MultisampleX4 = 0x004,
    BGPUFormat_MultisampleX8 = 0x008,
    BGPUFormat_MultisampleX16 = 0x010,
    BGPUFormat_MultisampleResolve = 0x020,
    BGPUFormat_StorageReadOnly = 0x040,
    BGPUFormat_StorageWriteOnly = 0x080,
    BGPUFormat_StorageReadWrite = 0x100,
    BGPUFormat_StorageAtomic = 0x200,
    BGPUFormat_Blendable = 0x400,
};

typedef struct BGPUFormatFeatures {
    // Only those that webgpu.h has. BGPUFormat_StorageAtomic says whether the format can be used with atomics.
    WGPUTextureUsage usages;
    uint32_t flags;
} BGPUFormatFeatures;

// Reports adapter capabilities. A recognized format returns WGPUStatus_Success even when
// both fields are zero. An unknown format returns WGPUStatus_Error and clears both fields.
// A NULL output pointer also returns WGPUStatus_Error.
// Request WGPUNativeFeature_TextureAdapterSpecificFormatFeatures for adapter-specific
// support. The device still needs the features required by the format and the operation.
WGPUStatus bgpu_native_format_features(WGPUAdapter adapter, WGPUTextureFormat format, BGPUFormatFeatures *features);

#ifdef __cplusplus
}
#endif
#endif
