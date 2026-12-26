# bgpu-native

bgpu for C. It has the interface of [`webgpu.h`](https://github.com/webgpu-native/webgpu-headers) and of the `wgpu.h` of
[wgpu-native](https://github.com/gfx-rs/wgpu-native) v29.0.1.1, so a program that uses wgpu-native can use this library in its place. The program does
not change and is not built again.

It is new. What works is said under [Status](#status).

## Build

On Windows, with Blood 0.0.23:

```sh
blood build bgpu_native --emit cdylib --release -o wgpu_native.dll
```

That writes `wgpu_native.dll`, and `wgpu_native.lib` to link with. The headers are those of wgpu-native.

## Use

Windows takes the first `wgpu_native.dll` that it finds: beside the program, and then in the folders of `PATH`. So this runs a program with bgpu:

```sh
PATH="$PWD:$PATH" program.exe
```

## Status

184 of the 228 functions of both headers are here: instances, adapters, devices, buffers, textures, samplers, shaders in WGSL and SPIR-V, bindings,
pipelines, compute and render passes, copies, queries, error scopes, callbacks and surfaces. A function that is missing says so when it is called, and
gives `NULL` or 0.

Missing are render bundles, pipelines made in the background, `wgpuInstanceWaitAny`, `wgpuGetProcAddress`, what a shader's compiler has to say, and the
functions of `wgpu.h` for Metal, pipeline statistics and many indirect draws at once. Labels that are set later are not kept.

It has run on Windows, with Vulkan and Direct3D 12 on one GPU. There a test program with a compute pass, a texture, blending and a copy to memory gives the
same bytes as with wgpu-native. So do 90 frames of two films of [Bloodshot](https://github.com/anomalyco/bloodshot) with motion blur, which it draws with
`webgpu.h`. Surfaces, queries, indirect draws and shaders in SPIR-V are written, and nobody has tried them. Neither has the library run on Linux or macOS.

An error that no scope caught goes to the callback of the device, and without one it ends the program, as in wgpu-native.

## How it is made

`tools/native-abi.py` reads both headers and writes `abi.blood`, with the structs and numbers, and `exports.blood`, with the functions. What a function does is
in the `do_...` function of its name in the other files. A pointer that C gets is a small record that is read without a lock, and `object.blood` says what is behind
it. The steps of passes are written down, and bgpu gets them 256 at a time: that is in `steps.blood`.
