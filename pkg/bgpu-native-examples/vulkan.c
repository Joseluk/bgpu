// Calls the function that this package adds to the library. `vulkan [vulkan|dx12|gl]`.
#include "../bgpu-native/tests/common.h"

uint64_t example_vulkan_device(WGPUDevice device);

int main(int n, char **v) {
    WGPUInstance i = wgpuCreateInstance(NULL);
    WGPUBackendType which = backend_named(n > 1 ? v[1] : "vulkan");
    WGPUAdapter a = get_adapter(i, which);
    Heard errors = { 0 };
    WGPUDevice d = get_device(a, NULL, 0, NULL, &errors), other = get_device(a, NULL, 0, NULL, &errors);
    uint64_t raw = example_vulkan_device(d);
    CHECK((raw != 0) == (which == WGPUBackendType_Vulkan));
    CHECK(raw == example_vulkan_device(d) && (!raw || raw != example_vulkan_device(other)));
    CHECK(errors.calls == 0, " but %s", errors.text);
    wgpuDeviceRelease(other);
    wgpuDeviceRelease(d);
    wgpuAdapterRelease(a);
    wgpuInstanceRelease(i);
    printf("%d checks, %d wrong\n", CHECKS, WRONG);
    return WRONG != 0;
}
