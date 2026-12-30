# bgpu-native

bgpu for programs that are not in Blood. It is written in Blood, like the rest, and has the C interface of [`webgpu.h`](https://github.com/webgpu-native/webgpu-headers) and of the `wgpu.h` of
[wgpu-native](https://github.com/gfx-rs/wgpu-native) v29.0.1.1, so a program that uses wgpu-native can use this library in its place. The program does
not change and is not built again.

It is new. What works is said under [Status](#status).

## Get it

The [releases](https://github.com/Joseluk/bgpu/releases) named `bgpu-native` have it built for Windows and Linux on x86-64, laid out as the packages of
wgpu-native. GitHub builds and tests them: see [the workflow](../../.github/workflows/native.yml).

## Build

With Blood 0.0.23 or later on Windows and Linux:

```sh
blood build bgpu_native --emit cdylib --release -o wgpu_native.dll
blood build bgpu_native --emit cdylib --release -o libwgpu_native.so
```

On Windows that writes `wgpu_native.lib` too, to link with. The headers are those of wgpu-native.
`--emit staticlib` makes a static library, and [`tools/native-package.sh`](../../tools/native-package.sh) lays all of it out and leaves only the names of the
headers in it.

## Use

Windows takes the first `wgpu_native.dll` that it finds: beside the program, and then in the folders of `PATH`. Linux looks in `LD_LIBRARY_PATH` first. So
this runs a program with bgpu:

```sh
PATH="$PWD:$PATH" program.exe
LD_LIBRARY_PATH="$PWD" ./program
```

## Status

All 228 functions of both headers are here, with what `wgpu.h` adds to the structs of `webgpu.h`. That includes
`wgpuInstanceWaitAny`, `wgpuGetProcAddress`, labels that are set later, and what a shader's compiler has to say.

It has run on Windows with Vulkan, Direct3D 12 and OpenGL on one GPU, and on Linux with the software Vulkan and OpenGL of Mesa. A picture with a compute
pass, a texture and blending is the same bytes as with wgpu-native on all of them. So are 90 frames of two films of
[Bloodshot](https://github.com/anomalyco/bloodshot) with motion blur on Windows, which it draws with `webgpu.h`. The Metal archive and library extensions have also been tested on an Apple M5.

What is not there, or is different:

- `wgpuDeviceGetNativeMetalDevice` and the two like it answer `NULL`. External textures and surfaces of Android are not there.
- A pipeline that is asked for with `wgpuDeviceCreateRenderPipelineAsync` or its like for compute is made before the function returns, and the callback is
  called in it. Other threads can use the device meanwhile.
- `wgpuDeviceDestroy` tells the callback for lost devices. To release a device does not.
- Error scopes belong to the thread that pushed them, as `webgpu.h` has it.
- A label that is set later is told by errors. Debuggers of the driver show the first one.

An error that no scope caught goes to the callback of the device, and without one it ends the program, as in wgpu-native. So does a pointer that is `NULL` or
was released. What goes wrong where there is no device goes to the log: see `wgpuSetLogCallback`.

## Test

The tests are programs in C, built with Clang and the headers of wgpu-native. `INCLUDE` is the folder that has `webgpu/webgpu.h` in it:

```sh
sh pkg/bgpu-native/tests/run.sh INCLUDE wgpu_native.dll vulkan dx12
sh pkg/bgpu-native/tests/run.sh INCLUDE libwgpu_native.so vulkan
```

- `functions.c` calls every function that needs no window, and checks what it does. `window.c` calls the others.
- `threads.c` has nine threads make, use and release things of one device at the same time.
- `churn.c` makes and releases 100,000 of each kind of thing, and the memory has to stop growing.
- `picture.c` writes a picture to a file. With `REFERENCE` set to a folder with the library of wgpu-native, both have to write the same.
- `rays.c` builds acceleration structures and traces rays through them, if the GPU can.
- `mesh.c` draws with mesh shaders, if the GPU can.
- `layout.h` has the sizes of all structs, and where their fields are. The headers and Blood have to agree with it.
- `bench.c` says what calls cost. `run.sh` does not run it.

## How it is made

`tools/native-abi.py` reads both headers and writes `abi.blood`, with the structs and numbers, `exports.blood`, with the functions, `procs.c`, with their names
for `wgpuGetProcAddress`, and the sizes for the tests. What a function does is in the `do_...` function of its name in the other files. A pointer that C gets is a
small record that is read without a lock, and `object.blood` says what is behind it. The steps of passes are written down, and bgpu gets them 256 at a time: that
is in `steps.blood`. `log.c` holds what belongs to the whole program.

## Add functions of your own

A program in C may need something that the headers have no name for and that nobody else needs, such as the `VkDevice` behind a `WGPUDevice`. A package can
build the library with functions of its own beside those of the headers, without a change to this one. [bgpu-native-examples](../bgpu-native-examples/) does:

1. Its manifest has `bgpu_native` as a dependency, and `wgpu*`, `bgpu_native_*` and the names of its own functions in `ffi`.
2. `tools/native-abi.py` writes the functions of the headers for it:
   `python tools/native-abi.py INCLUDE/webgpu exports bgpu_native_examples > pkg/bgpu-native-examples/exports.blood`. Names after that of the package are left
   out, for functions that it writes itself in another way.
3. Its own functions have `@export` too. `device_of`, `buffer_of`, `texture_of`, `view_of_` and the like give what is behind a pointer, `encode`, `draw`,
   `compute` and `bundle` do something with an encoder or a pass that is open, and `do_...` is what a function of the headers does.
4. `blood build bgpu_native_examples --emit cdylib --release -o libwgpu_native.so` builds it.

`wgpuGetProcAddress` only knows the functions of the headers.

## Ray tracing

The optional [bgpu_rays.h](bgpu_rays.h) lets shaders trace rays through triangles and boxes. Include
`WGPUNativeFeature_RayQuery` in the device request to use all five adapter limits reported by `bgpu_native_ray_limits`,
including the combined per-stage limit for buffers and acceleration structures. On Direct3D 12, ray queries require DXC.
For example, put the Windows SDK's matching x64 `dxcompiler.dll` and `dxil.dll` beside the test executable.

Create input buffers with `bgpu_native_ray_blas_input` and specify only additional WebGPU usages in the descriptor.
For hit vertex positions, check `bgpu_native_has_option(adapter, BGPUDeviceOption_RayHitVertexReturn)` and pass that
option to `bgpu_native_request_device` alongside the ordinary descriptor with `RayQuery` explicitly required.
[bgpu_options.h](bgpu_options.h) declares these direct exports. An empty option list works like `wgpuAdapterRequestDevice`.
`BGPUDeviceOption_LowMemory` takes GPU memory in small blocks, as `MemoryHints::MemoryUsage` of wgpu does.
Private options add no feature numbers or usage bits to the WebGPU API.

Make the structures with `bgpu_native_ray_blas` and `bgpu_native_ray_tlas`, fill them with `bgpu_native_ray_build`, and give the top level one to a shader with
`bgpu_native_ray_bind_group`. That and `bgpu_native_ray_bind_group_layout` take the descriptors of `webgpu.h`, with the structures beside them, and what they
give are ordinary WebGPU objects. Errors go where all others go. Arrays of structures and ray tracing pipelines are not there.

## What formats can do

Call `bgpu_native_format_features` from the optional [bgpu_format.h](bgpu_format.h) to query an adapter before requesting a device.
For a recognized format the call returns `WGPUStatus_Success`. Check the returned usages and flags for the operation you need.
Both fields can be zero. An unknown format returns `WGPUStatus_Error` and clears both fields. A null output pointer also returns an error.

Request `WGPUNativeFeature_TextureAdapterSpecificFormatFeatures` to use adapter-specific capabilities such as extra sample counts.
The device still needs the features required by the format and operation. For example, sampling a BC1 texture requires
`WGPUFeatureName_TextureCompressionBC`, and filtering an R32Float texture requires `WGPUFeatureName_Float32Filterable`.
`BGPUFormat_StorageAtomic` reports adapter support for atomics. It does not enable them on the device or add a usage bit to `webgpu.h`.

## Color spaces

Call `bgpu_native_surface_color_spaces` from the optional [bgpu_surface.h](bgpu_surface.h) to query in which color spaces a surface can show a format.
It also reports those that `webgpu.h` has no names for, such as extended linear sRGB and PQ for HDR. Pass one of them to `bgpu_native_surface_configure`,
which otherwise works like `wgpuSurfaceConfigure`. bgpu does not convert colors to it, so shaders have to write values of that color space.

## Atomic textures

The optional [bgpu_atomic.h](bgpu_atomic.h) lets shaders use atomics on storage textures of `R32Uint`, `R32Sint` and `R64Uint`.
Call `bgpu_native_atomic_has_format` to query an adapter. Then request `WGPUNativeFeature_TextureAtomic`, and for `R64Uint` also
`WGPUNativeFeature_TextureInt64Atomic` and `WGPUNativeFeature_ShaderInt64`.

Create the texture with `bgpu_native_atomic_texture` and its layout with `bgpu_native_atomic_bind_group_layout`. Both take the descriptors of `webgpu.h`
and return ordinary objects. A layout cannot have both atomic textures and acceleration structures, because each has its own function. Use two groups for that.

## Mesh shaders

The optional [bgpu_mesh.h](bgpu_mesh.h) creates render pipelines with a mesh shader, and an optional task shader, in place of the vertex shader.
Check `bgpu_native_has_option(adapter, BGPUDeviceOption_MeshShader)` and pass that option to `bgpu_native_request_device`. The device then also gets
the twelve limits that `bgpu_native_mesh_limits` reports. Ordinary limits stay as requested.

Create the pipeline with `bgpu_native_mesh_pipeline` and draw with `bgpu_native_mesh_draw`, or with the two functions that read the counts from a buffer.
Mesh draws need such a pipeline, and ordinary draws cannot use it. A bind group layout for these stages comes from
`bgpu_native_mesh_bind_group_layout`, or from the pipeline if it has no layout of its own.

## SPIR-V that you trust

`wgpuDeviceCreateShaderModuleSpirV` reads and validates SPIR-V like any other shader, and refuses what `bnaga` does not know. The optional
[bgpu_spirv.h](bgpu_spirv.h) has `bgpu_native_spirv_trusted_module`, which gives the words to the Vulkan driver unchanged. **Only use it for modules that
you trust**: bgpu does not validate them, and the header says what you guarantee.

Check `bgpu_native_has_option(adapter, BGPUDeviceOption_TrustedSpirV)`, which only Vulkan adapters have, and pass that option to
`bgpu_native_request_device`. Pipelines with such a module need a pipeline layout and cannot set constants.

## Metal pipeline archives

The optional [bgpu_metal.h](bgpu_metal.h) functions are direct exports of bgpu-native. The standard WebGPU headers,
procedure table and descriptor layouts are unchanged. Request `WGPUNativeFeature_PipelineCache` and use
`bgpu_native_metal_archive` with a null path for an empty archive. Set `archive` and `addToCache` in
`BGPUMetalPipelineOptions` for `bgpu_native_metal_compute` or `bgpu_native_metal_render`. Serialize once with
`bgpu_native_metal_serialize` and release with `bgpu_native_metal_release`. Reopen the file with the same device
configuration. On a strict lookup with a non-null `miss` pointer, a miss returns NULL and writes 1. Count the
descriptor's label and retry with `failOnBinaryArchiveMiss` cleared. Without that pointer the error uses WebGPU scopes.

The two `_msl` functions call back synchronously for each stage without building a pipeline. Compile those texts offline
and pass the trusted bytes and matching keys to `bgpu_native_metal_libraries`. This replaces the device's table for
both standard and extended creation calls. See the [cook guide](../bgpu/metal.md) for key semantics and limitations.
