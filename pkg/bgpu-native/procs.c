// The table of wgpuGetProcAddress. Written by tools/native-abi.py: change that and not this.
#include <stddef.h>
#include <string.h>
void wgpuAdapterAddRef(void);
void wgpuAdapterGetFeatures(void);
void wgpuAdapterGetInfo(void);
void wgpuAdapterGetLimits(void);
void wgpuAdapterHasFeature(void);
void wgpuAdapterInfoFreeMembers(void);
void wgpuAdapterRelease(void);
void wgpuAdapterRequestDevice(void);
void wgpuBindGroupAddRef(void);
void wgpuBindGroupLayoutAddRef(void);
void wgpuBindGroupLayoutRelease(void);
void wgpuBindGroupLayoutSetLabel(void);
void wgpuBindGroupRelease(void);
void wgpuBindGroupSetLabel(void);
void wgpuBufferAddRef(void);
void wgpuBufferDestroy(void);
void wgpuBufferGetConstMappedRange(void);
void wgpuBufferGetMapState(void);
void wgpuBufferGetMappedRange(void);
void wgpuBufferGetSize(void);
void wgpuBufferGetUsage(void);
void wgpuBufferMapAsync(void);
void wgpuBufferReadMappedRange(void);
void wgpuBufferRelease(void);
void wgpuBufferSetLabel(void);
void wgpuBufferUnmap(void);
void wgpuBufferWriteMappedRange(void);
void wgpuCommandBufferAddRef(void);
void wgpuCommandBufferRelease(void);
void wgpuCommandBufferSetLabel(void);
void wgpuCommandEncoderAddRef(void);
void wgpuCommandEncoderBeginComputePass(void);
void wgpuCommandEncoderBeginRenderPass(void);
void wgpuCommandEncoderClearBuffer(void);
void wgpuCommandEncoderClearTexture(void);
void wgpuCommandEncoderCopyBufferToBuffer(void);
void wgpuCommandEncoderCopyBufferToTexture(void);
void wgpuCommandEncoderCopyTextureToBuffer(void);
void wgpuCommandEncoderCopyTextureToTexture(void);
void wgpuCommandEncoderFinish(void);
void wgpuCommandEncoderInsertDebugMarker(void);
void wgpuCommandEncoderPopDebugGroup(void);
void wgpuCommandEncoderPushDebugGroup(void);
void wgpuCommandEncoderRelease(void);
void wgpuCommandEncoderResolveQuerySet(void);
void wgpuCommandEncoderSetLabel(void);
void wgpuCommandEncoderWriteTimestamp(void);
void wgpuComputePassEncoderAddRef(void);
void wgpuComputePassEncoderBeginPipelineStatisticsQuery(void);
void wgpuComputePassEncoderDispatchWorkgroups(void);
void wgpuComputePassEncoderDispatchWorkgroupsIndirect(void);
void wgpuComputePassEncoderEnd(void);
void wgpuComputePassEncoderEndPipelineStatisticsQuery(void);
void wgpuComputePassEncoderInsertDebugMarker(void);
void wgpuComputePassEncoderPopDebugGroup(void);
void wgpuComputePassEncoderPushDebugGroup(void);
void wgpuComputePassEncoderRelease(void);
void wgpuComputePassEncoderSetBindGroup(void);
void wgpuComputePassEncoderSetImmediates(void);
void wgpuComputePassEncoderSetLabel(void);
void wgpuComputePassEncoderSetPipeline(void);
void wgpuComputePassEncoderWriteTimestamp(void);
void wgpuComputePipelineAddRef(void);
void wgpuComputePipelineGetBindGroupLayout(void);
void wgpuComputePipelineRelease(void);
void wgpuComputePipelineSetLabel(void);
void wgpuCreateInstance(void);
void wgpuDeviceAddRef(void);
void wgpuDeviceCreateBindGroup(void);
void wgpuDeviceCreateBindGroupLayout(void);
void wgpuDeviceCreateBuffer(void);
void wgpuDeviceCreateCommandEncoder(void);
void wgpuDeviceCreateComputePipeline(void);
void wgpuDeviceCreateComputePipelineAsync(void);
void wgpuDeviceCreatePipelineLayout(void);
void wgpuDeviceCreateQuerySet(void);
void wgpuDeviceCreateRenderBundleEncoder(void);
void wgpuDeviceCreateRenderPipeline(void);
void wgpuDeviceCreateRenderPipelineAsync(void);
void wgpuDeviceCreateSampler(void);
void wgpuDeviceCreateShaderModule(void);
void wgpuDeviceCreateShaderModuleSpirV(void);
void wgpuDeviceCreateShaderModuleTrusted(void);
void wgpuDeviceCreateTexture(void);
void wgpuDeviceDestroy(void);
void wgpuDeviceGetAdapterInfo(void);
void wgpuDeviceGetFeatures(void);
void wgpuDeviceGetLimits(void);
void wgpuDeviceGetLostFuture(void);
void wgpuDeviceGetNativeMetalDevice(void);
void wgpuDeviceGetQueue(void);
void wgpuDeviceHasFeature(void);
void wgpuDevicePoll(void);
void wgpuDevicePopErrorScope(void);
void wgpuDevicePushErrorScope(void);
void wgpuDeviceRelease(void);
void wgpuDeviceSetLabel(void);
void wgpuDeviceStartGraphicsDebuggerCapture(void);
void wgpuDeviceStopGraphicsDebuggerCapture(void);
void wgpuExternalTextureAddRef(void);
void wgpuExternalTextureRelease(void);
void wgpuExternalTextureSetLabel(void);
void wgpuGenerateReport(void);
void wgpuGetInstanceFeatures(void);
void wgpuGetInstanceLimits(void);
void wgpuGetProcAddress(void);
void wgpuGetVersion(void);
void wgpuHasInstanceFeature(void);
void wgpuInstanceAddRef(void);
void wgpuInstanceCreateSurface(void);
void wgpuInstanceEnumerateAdapters(void);
void wgpuInstanceGetWGSLLanguageFeatures(void);
void wgpuInstanceHasWGSLLanguageFeature(void);
void wgpuInstanceProcessEvents(void);
void wgpuInstanceRelease(void);
void wgpuInstanceRequestAdapter(void);
void wgpuInstanceWaitAny(void);
void wgpuPipelineLayoutAddRef(void);
void wgpuPipelineLayoutRelease(void);
void wgpuPipelineLayoutSetLabel(void);
void wgpuQuerySetAddRef(void);
void wgpuQuerySetDestroy(void);
void wgpuQuerySetGetCount(void);
void wgpuQuerySetGetType(void);
void wgpuQuerySetRelease(void);
void wgpuQuerySetSetLabel(void);
void wgpuQueueAddRef(void);
void wgpuQueueGetNativeMetalCommandQueue(void);
void wgpuQueueGetTimestampPeriod(void);
void wgpuQueueOnSubmittedWorkDone(void);
void wgpuQueueRelease(void);
void wgpuQueueSetLabel(void);
void wgpuQueueSubmit(void);
void wgpuQueueSubmitForIndex(void);
void wgpuQueueWriteBuffer(void);
void wgpuQueueWriteTexture(void);
void wgpuRenderBundleAddRef(void);
void wgpuRenderBundleEncoderAddRef(void);
void wgpuRenderBundleEncoderDraw(void);
void wgpuRenderBundleEncoderDrawIndexed(void);
void wgpuRenderBundleEncoderDrawIndexedIndirect(void);
void wgpuRenderBundleEncoderDrawIndirect(void);
void wgpuRenderBundleEncoderFinish(void);
void wgpuRenderBundleEncoderInsertDebugMarker(void);
void wgpuRenderBundleEncoderPopDebugGroup(void);
void wgpuRenderBundleEncoderPushDebugGroup(void);
void wgpuRenderBundleEncoderRelease(void);
void wgpuRenderBundleEncoderSetBindGroup(void);
void wgpuRenderBundleEncoderSetImmediates(void);
void wgpuRenderBundleEncoderSetIndexBuffer(void);
void wgpuRenderBundleEncoderSetLabel(void);
void wgpuRenderBundleEncoderSetPipeline(void);
void wgpuRenderBundleEncoderSetVertexBuffer(void);
void wgpuRenderBundleRelease(void);
void wgpuRenderBundleSetLabel(void);
void wgpuRenderPassEncoderAddRef(void);
void wgpuRenderPassEncoderBeginOcclusionQuery(void);
void wgpuRenderPassEncoderBeginPipelineStatisticsQuery(void);
void wgpuRenderPassEncoderDraw(void);
void wgpuRenderPassEncoderDrawIndexed(void);
void wgpuRenderPassEncoderDrawIndexedIndirect(void);
void wgpuRenderPassEncoderDrawIndirect(void);
void wgpuRenderPassEncoderEnd(void);
void wgpuRenderPassEncoderEndOcclusionQuery(void);
void wgpuRenderPassEncoderEndPipelineStatisticsQuery(void);
void wgpuRenderPassEncoderExecuteBundles(void);
void wgpuRenderPassEncoderInsertDebugMarker(void);
void wgpuRenderPassEncoderMultiDrawIndexedIndirect(void);
void wgpuRenderPassEncoderMultiDrawIndexedIndirectCount(void);
void wgpuRenderPassEncoderMultiDrawIndirect(void);
void wgpuRenderPassEncoderMultiDrawIndirectCount(void);
void wgpuRenderPassEncoderPopDebugGroup(void);
void wgpuRenderPassEncoderPushDebugGroup(void);
void wgpuRenderPassEncoderRelease(void);
void wgpuRenderPassEncoderSetBindGroup(void);
void wgpuRenderPassEncoderSetBlendConstant(void);
void wgpuRenderPassEncoderSetImmediates(void);
void wgpuRenderPassEncoderSetIndexBuffer(void);
void wgpuRenderPassEncoderSetLabel(void);
void wgpuRenderPassEncoderSetPipeline(void);
void wgpuRenderPassEncoderSetScissorRect(void);
void wgpuRenderPassEncoderSetStencilReference(void);
void wgpuRenderPassEncoderSetVertexBuffer(void);
void wgpuRenderPassEncoderSetViewport(void);
void wgpuRenderPassEncoderWriteTimestamp(void);
void wgpuRenderPipelineAddRef(void);
void wgpuRenderPipelineGetBindGroupLayout(void);
void wgpuRenderPipelineRelease(void);
void wgpuRenderPipelineSetLabel(void);
void wgpuSamplerAddRef(void);
void wgpuSamplerRelease(void);
void wgpuSamplerSetLabel(void);
void wgpuSetLogCallback(void);
void wgpuSetLogLevel(void);
void wgpuShaderModuleAddRef(void);
void wgpuShaderModuleGetCompilationInfo(void);
void wgpuShaderModuleRelease(void);
void wgpuShaderModuleSetLabel(void);
void wgpuSupportedFeaturesFreeMembers(void);
void wgpuSupportedInstanceFeaturesFreeMembers(void);
void wgpuSupportedWGSLLanguageFeaturesFreeMembers(void);
void wgpuSurfaceAddRef(void);
void wgpuSurfaceCapabilitiesFreeMembers(void);
void wgpuSurfaceConfigure(void);
void wgpuSurfaceGetCapabilities(void);
void wgpuSurfaceGetCurrentTexture(void);
void wgpuSurfacePresent(void);
void wgpuSurfaceRelease(void);
void wgpuSurfaceSetLabel(void);
void wgpuSurfaceUnconfigure(void);
void wgpuTextureAddRef(void);
void wgpuTextureCreateView(void);
void wgpuTextureDestroy(void);
void wgpuTextureGetDepthOrArrayLayers(void);
void wgpuTextureGetDimension(void);
void wgpuTextureGetFormat(void);
void wgpuTextureGetHeight(void);
void wgpuTextureGetMipLevelCount(void);
void wgpuTextureGetNativeMetalTexture(void);
void wgpuTextureGetSampleCount(void);
void wgpuTextureGetTextureBindingViewDimension(void);
void wgpuTextureGetUsage(void);
void wgpuTextureGetWidth(void);
void wgpuTextureRelease(void);
void wgpuTextureSetLabel(void);
void wgpuTextureViewAddRef(void);
void wgpuTextureViewRelease(void);
void wgpuTextureViewSetLabel(void);
static const struct { const char *name; void (*proc)(void); } PROCS[] = {
    { "wgpuAdapterAddRef", wgpuAdapterAddRef },
    { "wgpuAdapterGetFeatures", wgpuAdapterGetFeatures },
    { "wgpuAdapterGetInfo", wgpuAdapterGetInfo },
    { "wgpuAdapterGetLimits", wgpuAdapterGetLimits },
    { "wgpuAdapterHasFeature", wgpuAdapterHasFeature },
    { "wgpuAdapterInfoFreeMembers", wgpuAdapterInfoFreeMembers },
    { "wgpuAdapterRelease", wgpuAdapterRelease },
    { "wgpuAdapterRequestDevice", wgpuAdapterRequestDevice },
    { "wgpuBindGroupAddRef", wgpuBindGroupAddRef },
    { "wgpuBindGroupLayoutAddRef", wgpuBindGroupLayoutAddRef },
    { "wgpuBindGroupLayoutRelease", wgpuBindGroupLayoutRelease },
    { "wgpuBindGroupLayoutSetLabel", wgpuBindGroupLayoutSetLabel },
    { "wgpuBindGroupRelease", wgpuBindGroupRelease },
    { "wgpuBindGroupSetLabel", wgpuBindGroupSetLabel },
    { "wgpuBufferAddRef", wgpuBufferAddRef },
    { "wgpuBufferDestroy", wgpuBufferDestroy },
    { "wgpuBufferGetConstMappedRange", wgpuBufferGetConstMappedRange },
    { "wgpuBufferGetMapState", wgpuBufferGetMapState },
    { "wgpuBufferGetMappedRange", wgpuBufferGetMappedRange },
    { "wgpuBufferGetSize", wgpuBufferGetSize },
    { "wgpuBufferGetUsage", wgpuBufferGetUsage },
    { "wgpuBufferMapAsync", wgpuBufferMapAsync },
    { "wgpuBufferReadMappedRange", wgpuBufferReadMappedRange },
    { "wgpuBufferRelease", wgpuBufferRelease },
    { "wgpuBufferSetLabel", wgpuBufferSetLabel },
    { "wgpuBufferUnmap", wgpuBufferUnmap },
    { "wgpuBufferWriteMappedRange", wgpuBufferWriteMappedRange },
    { "wgpuCommandBufferAddRef", wgpuCommandBufferAddRef },
    { "wgpuCommandBufferRelease", wgpuCommandBufferRelease },
    { "wgpuCommandBufferSetLabel", wgpuCommandBufferSetLabel },
    { "wgpuCommandEncoderAddRef", wgpuCommandEncoderAddRef },
    { "wgpuCommandEncoderBeginComputePass", wgpuCommandEncoderBeginComputePass },
    { "wgpuCommandEncoderBeginRenderPass", wgpuCommandEncoderBeginRenderPass },
    { "wgpuCommandEncoderClearBuffer", wgpuCommandEncoderClearBuffer },
    { "wgpuCommandEncoderClearTexture", wgpuCommandEncoderClearTexture },
    { "wgpuCommandEncoderCopyBufferToBuffer", wgpuCommandEncoderCopyBufferToBuffer },
    { "wgpuCommandEncoderCopyBufferToTexture", wgpuCommandEncoderCopyBufferToTexture },
    { "wgpuCommandEncoderCopyTextureToBuffer", wgpuCommandEncoderCopyTextureToBuffer },
    { "wgpuCommandEncoderCopyTextureToTexture", wgpuCommandEncoderCopyTextureToTexture },
    { "wgpuCommandEncoderFinish", wgpuCommandEncoderFinish },
    { "wgpuCommandEncoderInsertDebugMarker", wgpuCommandEncoderInsertDebugMarker },
    { "wgpuCommandEncoderPopDebugGroup", wgpuCommandEncoderPopDebugGroup },
    { "wgpuCommandEncoderPushDebugGroup", wgpuCommandEncoderPushDebugGroup },
    { "wgpuCommandEncoderRelease", wgpuCommandEncoderRelease },
    { "wgpuCommandEncoderResolveQuerySet", wgpuCommandEncoderResolveQuerySet },
    { "wgpuCommandEncoderSetLabel", wgpuCommandEncoderSetLabel },
    { "wgpuCommandEncoderWriteTimestamp", wgpuCommandEncoderWriteTimestamp },
    { "wgpuComputePassEncoderAddRef", wgpuComputePassEncoderAddRef },
    { "wgpuComputePassEncoderBeginPipelineStatisticsQuery", wgpuComputePassEncoderBeginPipelineStatisticsQuery },
    { "wgpuComputePassEncoderDispatchWorkgroups", wgpuComputePassEncoderDispatchWorkgroups },
    { "wgpuComputePassEncoderDispatchWorkgroupsIndirect", wgpuComputePassEncoderDispatchWorkgroupsIndirect },
    { "wgpuComputePassEncoderEnd", wgpuComputePassEncoderEnd },
    { "wgpuComputePassEncoderEndPipelineStatisticsQuery", wgpuComputePassEncoderEndPipelineStatisticsQuery },
    { "wgpuComputePassEncoderInsertDebugMarker", wgpuComputePassEncoderInsertDebugMarker },
    { "wgpuComputePassEncoderPopDebugGroup", wgpuComputePassEncoderPopDebugGroup },
    { "wgpuComputePassEncoderPushDebugGroup", wgpuComputePassEncoderPushDebugGroup },
    { "wgpuComputePassEncoderRelease", wgpuComputePassEncoderRelease },
    { "wgpuComputePassEncoderSetBindGroup", wgpuComputePassEncoderSetBindGroup },
    { "wgpuComputePassEncoderSetImmediates", wgpuComputePassEncoderSetImmediates },
    { "wgpuComputePassEncoderSetLabel", wgpuComputePassEncoderSetLabel },
    { "wgpuComputePassEncoderSetPipeline", wgpuComputePassEncoderSetPipeline },
    { "wgpuComputePassEncoderWriteTimestamp", wgpuComputePassEncoderWriteTimestamp },
    { "wgpuComputePipelineAddRef", wgpuComputePipelineAddRef },
    { "wgpuComputePipelineGetBindGroupLayout", wgpuComputePipelineGetBindGroupLayout },
    { "wgpuComputePipelineRelease", wgpuComputePipelineRelease },
    { "wgpuComputePipelineSetLabel", wgpuComputePipelineSetLabel },
    { "wgpuCreateInstance", wgpuCreateInstance },
    { "wgpuDeviceAddRef", wgpuDeviceAddRef },
    { "wgpuDeviceCreateBindGroup", wgpuDeviceCreateBindGroup },
    { "wgpuDeviceCreateBindGroupLayout", wgpuDeviceCreateBindGroupLayout },
    { "wgpuDeviceCreateBuffer", wgpuDeviceCreateBuffer },
    { "wgpuDeviceCreateCommandEncoder", wgpuDeviceCreateCommandEncoder },
    { "wgpuDeviceCreateComputePipeline", wgpuDeviceCreateComputePipeline },
    { "wgpuDeviceCreateComputePipelineAsync", wgpuDeviceCreateComputePipelineAsync },
    { "wgpuDeviceCreatePipelineLayout", wgpuDeviceCreatePipelineLayout },
    { "wgpuDeviceCreateQuerySet", wgpuDeviceCreateQuerySet },
    { "wgpuDeviceCreateRenderBundleEncoder", wgpuDeviceCreateRenderBundleEncoder },
    { "wgpuDeviceCreateRenderPipeline", wgpuDeviceCreateRenderPipeline },
    { "wgpuDeviceCreateRenderPipelineAsync", wgpuDeviceCreateRenderPipelineAsync },
    { "wgpuDeviceCreateSampler", wgpuDeviceCreateSampler },
    { "wgpuDeviceCreateShaderModule", wgpuDeviceCreateShaderModule },
    { "wgpuDeviceCreateShaderModuleSpirV", wgpuDeviceCreateShaderModuleSpirV },
    { "wgpuDeviceCreateShaderModuleTrusted", wgpuDeviceCreateShaderModuleTrusted },
    { "wgpuDeviceCreateTexture", wgpuDeviceCreateTexture },
    { "wgpuDeviceDestroy", wgpuDeviceDestroy },
    { "wgpuDeviceGetAdapterInfo", wgpuDeviceGetAdapterInfo },
    { "wgpuDeviceGetFeatures", wgpuDeviceGetFeatures },
    { "wgpuDeviceGetLimits", wgpuDeviceGetLimits },
    { "wgpuDeviceGetLostFuture", wgpuDeviceGetLostFuture },
    { "wgpuDeviceGetNativeMetalDevice", wgpuDeviceGetNativeMetalDevice },
    { "wgpuDeviceGetQueue", wgpuDeviceGetQueue },
    { "wgpuDeviceHasFeature", wgpuDeviceHasFeature },
    { "wgpuDevicePoll", wgpuDevicePoll },
    { "wgpuDevicePopErrorScope", wgpuDevicePopErrorScope },
    { "wgpuDevicePushErrorScope", wgpuDevicePushErrorScope },
    { "wgpuDeviceRelease", wgpuDeviceRelease },
    { "wgpuDeviceSetLabel", wgpuDeviceSetLabel },
    { "wgpuDeviceStartGraphicsDebuggerCapture", wgpuDeviceStartGraphicsDebuggerCapture },
    { "wgpuDeviceStopGraphicsDebuggerCapture", wgpuDeviceStopGraphicsDebuggerCapture },
    { "wgpuExternalTextureAddRef", wgpuExternalTextureAddRef },
    { "wgpuExternalTextureRelease", wgpuExternalTextureRelease },
    { "wgpuExternalTextureSetLabel", wgpuExternalTextureSetLabel },
    { "wgpuGenerateReport", wgpuGenerateReport },
    { "wgpuGetInstanceFeatures", wgpuGetInstanceFeatures },
    { "wgpuGetInstanceLimits", wgpuGetInstanceLimits },
    { "wgpuGetProcAddress", wgpuGetProcAddress },
    { "wgpuGetVersion", wgpuGetVersion },
    { "wgpuHasInstanceFeature", wgpuHasInstanceFeature },
    { "wgpuInstanceAddRef", wgpuInstanceAddRef },
    { "wgpuInstanceCreateSurface", wgpuInstanceCreateSurface },
    { "wgpuInstanceEnumerateAdapters", wgpuInstanceEnumerateAdapters },
    { "wgpuInstanceGetWGSLLanguageFeatures", wgpuInstanceGetWGSLLanguageFeatures },
    { "wgpuInstanceHasWGSLLanguageFeature", wgpuInstanceHasWGSLLanguageFeature },
    { "wgpuInstanceProcessEvents", wgpuInstanceProcessEvents },
    { "wgpuInstanceRelease", wgpuInstanceRelease },
    { "wgpuInstanceRequestAdapter", wgpuInstanceRequestAdapter },
    { "wgpuInstanceWaitAny", wgpuInstanceWaitAny },
    { "wgpuPipelineLayoutAddRef", wgpuPipelineLayoutAddRef },
    { "wgpuPipelineLayoutRelease", wgpuPipelineLayoutRelease },
    { "wgpuPipelineLayoutSetLabel", wgpuPipelineLayoutSetLabel },
    { "wgpuQuerySetAddRef", wgpuQuerySetAddRef },
    { "wgpuQuerySetDestroy", wgpuQuerySetDestroy },
    { "wgpuQuerySetGetCount", wgpuQuerySetGetCount },
    { "wgpuQuerySetGetType", wgpuQuerySetGetType },
    { "wgpuQuerySetRelease", wgpuQuerySetRelease },
    { "wgpuQuerySetSetLabel", wgpuQuerySetSetLabel },
    { "wgpuQueueAddRef", wgpuQueueAddRef },
    { "wgpuQueueGetNativeMetalCommandQueue", wgpuQueueGetNativeMetalCommandQueue },
    { "wgpuQueueGetTimestampPeriod", wgpuQueueGetTimestampPeriod },
    { "wgpuQueueOnSubmittedWorkDone", wgpuQueueOnSubmittedWorkDone },
    { "wgpuQueueRelease", wgpuQueueRelease },
    { "wgpuQueueSetLabel", wgpuQueueSetLabel },
    { "wgpuQueueSubmit", wgpuQueueSubmit },
    { "wgpuQueueSubmitForIndex", wgpuQueueSubmitForIndex },
    { "wgpuQueueWriteBuffer", wgpuQueueWriteBuffer },
    { "wgpuQueueWriteTexture", wgpuQueueWriteTexture },
    { "wgpuRenderBundleAddRef", wgpuRenderBundleAddRef },
    { "wgpuRenderBundleEncoderAddRef", wgpuRenderBundleEncoderAddRef },
    { "wgpuRenderBundleEncoderDraw", wgpuRenderBundleEncoderDraw },
    { "wgpuRenderBundleEncoderDrawIndexed", wgpuRenderBundleEncoderDrawIndexed },
    { "wgpuRenderBundleEncoderDrawIndexedIndirect", wgpuRenderBundleEncoderDrawIndexedIndirect },
    { "wgpuRenderBundleEncoderDrawIndirect", wgpuRenderBundleEncoderDrawIndirect },
    { "wgpuRenderBundleEncoderFinish", wgpuRenderBundleEncoderFinish },
    { "wgpuRenderBundleEncoderInsertDebugMarker", wgpuRenderBundleEncoderInsertDebugMarker },
    { "wgpuRenderBundleEncoderPopDebugGroup", wgpuRenderBundleEncoderPopDebugGroup },
    { "wgpuRenderBundleEncoderPushDebugGroup", wgpuRenderBundleEncoderPushDebugGroup },
    { "wgpuRenderBundleEncoderRelease", wgpuRenderBundleEncoderRelease },
    { "wgpuRenderBundleEncoderSetBindGroup", wgpuRenderBundleEncoderSetBindGroup },
    { "wgpuRenderBundleEncoderSetImmediates", wgpuRenderBundleEncoderSetImmediates },
    { "wgpuRenderBundleEncoderSetIndexBuffer", wgpuRenderBundleEncoderSetIndexBuffer },
    { "wgpuRenderBundleEncoderSetLabel", wgpuRenderBundleEncoderSetLabel },
    { "wgpuRenderBundleEncoderSetPipeline", wgpuRenderBundleEncoderSetPipeline },
    { "wgpuRenderBundleEncoderSetVertexBuffer", wgpuRenderBundleEncoderSetVertexBuffer },
    { "wgpuRenderBundleRelease", wgpuRenderBundleRelease },
    { "wgpuRenderBundleSetLabel", wgpuRenderBundleSetLabel },
    { "wgpuRenderPassEncoderAddRef", wgpuRenderPassEncoderAddRef },
    { "wgpuRenderPassEncoderBeginOcclusionQuery", wgpuRenderPassEncoderBeginOcclusionQuery },
    { "wgpuRenderPassEncoderBeginPipelineStatisticsQuery", wgpuRenderPassEncoderBeginPipelineStatisticsQuery },
    { "wgpuRenderPassEncoderDraw", wgpuRenderPassEncoderDraw },
    { "wgpuRenderPassEncoderDrawIndexed", wgpuRenderPassEncoderDrawIndexed },
    { "wgpuRenderPassEncoderDrawIndexedIndirect", wgpuRenderPassEncoderDrawIndexedIndirect },
    { "wgpuRenderPassEncoderDrawIndirect", wgpuRenderPassEncoderDrawIndirect },
    { "wgpuRenderPassEncoderEnd", wgpuRenderPassEncoderEnd },
    { "wgpuRenderPassEncoderEndOcclusionQuery", wgpuRenderPassEncoderEndOcclusionQuery },
    { "wgpuRenderPassEncoderEndPipelineStatisticsQuery", wgpuRenderPassEncoderEndPipelineStatisticsQuery },
    { "wgpuRenderPassEncoderExecuteBundles", wgpuRenderPassEncoderExecuteBundles },
    { "wgpuRenderPassEncoderInsertDebugMarker", wgpuRenderPassEncoderInsertDebugMarker },
    { "wgpuRenderPassEncoderMultiDrawIndexedIndirect", wgpuRenderPassEncoderMultiDrawIndexedIndirect },
    { "wgpuRenderPassEncoderMultiDrawIndexedIndirectCount", wgpuRenderPassEncoderMultiDrawIndexedIndirectCount },
    { "wgpuRenderPassEncoderMultiDrawIndirect", wgpuRenderPassEncoderMultiDrawIndirect },
    { "wgpuRenderPassEncoderMultiDrawIndirectCount", wgpuRenderPassEncoderMultiDrawIndirectCount },
    { "wgpuRenderPassEncoderPopDebugGroup", wgpuRenderPassEncoderPopDebugGroup },
    { "wgpuRenderPassEncoderPushDebugGroup", wgpuRenderPassEncoderPushDebugGroup },
    { "wgpuRenderPassEncoderRelease", wgpuRenderPassEncoderRelease },
    { "wgpuRenderPassEncoderSetBindGroup", wgpuRenderPassEncoderSetBindGroup },
    { "wgpuRenderPassEncoderSetBlendConstant", wgpuRenderPassEncoderSetBlendConstant },
    { "wgpuRenderPassEncoderSetImmediates", wgpuRenderPassEncoderSetImmediates },
    { "wgpuRenderPassEncoderSetIndexBuffer", wgpuRenderPassEncoderSetIndexBuffer },
    { "wgpuRenderPassEncoderSetLabel", wgpuRenderPassEncoderSetLabel },
    { "wgpuRenderPassEncoderSetPipeline", wgpuRenderPassEncoderSetPipeline },
    { "wgpuRenderPassEncoderSetScissorRect", wgpuRenderPassEncoderSetScissorRect },
    { "wgpuRenderPassEncoderSetStencilReference", wgpuRenderPassEncoderSetStencilReference },
    { "wgpuRenderPassEncoderSetVertexBuffer", wgpuRenderPassEncoderSetVertexBuffer },
    { "wgpuRenderPassEncoderSetViewport", wgpuRenderPassEncoderSetViewport },
    { "wgpuRenderPassEncoderWriteTimestamp", wgpuRenderPassEncoderWriteTimestamp },
    { "wgpuRenderPipelineAddRef", wgpuRenderPipelineAddRef },
    { "wgpuRenderPipelineGetBindGroupLayout", wgpuRenderPipelineGetBindGroupLayout },
    { "wgpuRenderPipelineRelease", wgpuRenderPipelineRelease },
    { "wgpuRenderPipelineSetLabel", wgpuRenderPipelineSetLabel },
    { "wgpuSamplerAddRef", wgpuSamplerAddRef },
    { "wgpuSamplerRelease", wgpuSamplerRelease },
    { "wgpuSamplerSetLabel", wgpuSamplerSetLabel },
    { "wgpuSetLogCallback", wgpuSetLogCallback },
    { "wgpuSetLogLevel", wgpuSetLogLevel },
    { "wgpuShaderModuleAddRef", wgpuShaderModuleAddRef },
    { "wgpuShaderModuleGetCompilationInfo", wgpuShaderModuleGetCompilationInfo },
    { "wgpuShaderModuleRelease", wgpuShaderModuleRelease },
    { "wgpuShaderModuleSetLabel", wgpuShaderModuleSetLabel },
    { "wgpuSupportedFeaturesFreeMembers", wgpuSupportedFeaturesFreeMembers },
    { "wgpuSupportedInstanceFeaturesFreeMembers", wgpuSupportedInstanceFeaturesFreeMembers },
    { "wgpuSupportedWGSLLanguageFeaturesFreeMembers", wgpuSupportedWGSLLanguageFeaturesFreeMembers },
    { "wgpuSurfaceAddRef", wgpuSurfaceAddRef },
    { "wgpuSurfaceCapabilitiesFreeMembers", wgpuSurfaceCapabilitiesFreeMembers },
    { "wgpuSurfaceConfigure", wgpuSurfaceConfigure },
    { "wgpuSurfaceGetCapabilities", wgpuSurfaceGetCapabilities },
    { "wgpuSurfaceGetCurrentTexture", wgpuSurfaceGetCurrentTexture },
    { "wgpuSurfacePresent", wgpuSurfacePresent },
    { "wgpuSurfaceRelease", wgpuSurfaceRelease },
    { "wgpuSurfaceSetLabel", wgpuSurfaceSetLabel },
    { "wgpuSurfaceUnconfigure", wgpuSurfaceUnconfigure },
    { "wgpuTextureAddRef", wgpuTextureAddRef },
    { "wgpuTextureCreateView", wgpuTextureCreateView },
    { "wgpuTextureDestroy", wgpuTextureDestroy },
    { "wgpuTextureGetDepthOrArrayLayers", wgpuTextureGetDepthOrArrayLayers },
    { "wgpuTextureGetDimension", wgpuTextureGetDimension },
    { "wgpuTextureGetFormat", wgpuTextureGetFormat },
    { "wgpuTextureGetHeight", wgpuTextureGetHeight },
    { "wgpuTextureGetMipLevelCount", wgpuTextureGetMipLevelCount },
    { "wgpuTextureGetNativeMetalTexture", wgpuTextureGetNativeMetalTexture },
    { "wgpuTextureGetSampleCount", wgpuTextureGetSampleCount },
    { "wgpuTextureGetTextureBindingViewDimension", wgpuTextureGetTextureBindingViewDimension },
    { "wgpuTextureGetUsage", wgpuTextureGetUsage },
    { "wgpuTextureGetWidth", wgpuTextureGetWidth },
    { "wgpuTextureRelease", wgpuTextureRelease },
    { "wgpuTextureSetLabel", wgpuTextureSetLabel },
    { "wgpuTextureViewAddRef", wgpuTextureViewAddRef },
    { "wgpuTextureViewRelease", wgpuTextureViewRelease },
    { "wgpuTextureViewSetLabel", wgpuTextureViewSetLabel },
};

// The names are in order, so half of what is left goes each time.
void *bgpu_native_proc(const char *name, size_t length) {
    size_t from = 0, to = sizeof PROCS / sizeof PROCS[0];
    while (from < to) {
        size_t at = (from + to) / 2;
        int order = strncmp(name, PROCS[at].name, length);
        if (order == 0 && PROCS[at].name[length] != 0) order = -1;
        if (order == 0) return (void *)PROCS[at].proc;
        if (order < 0) to = at; else from = at + 1;
    }
    return NULL;
}
