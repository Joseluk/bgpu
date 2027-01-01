<p align="center">
  <img src="assets/logo.svg" width="220" alt="bgpu">
</p>

<p align="center">
  <b>A graphics and compute API written in Blood, ported from wgpu.</b><br>
  One API for desktop GPUs and the browser.
</p>

<p align="center">
  <a href="https://github.com/Joseluk/bgpu/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Joseluk/bgpu/ci.yml?branch=main&style=flat-square&label=ci"></a>
  <a href="https://github.com/Joseluk/bgpu/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Joseluk/bgpu?filter=v*&style=flat-square&color=dc1f3a"></a>
  <a href="https://github.com/anomalyco/blood"><img alt="Blood 0.0.23 or later" src="https://img.shields.io/badge/blood-0.0.23%2B-dc1f3a?style=flat-square"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-dc1f3a?style=flat-square"></a>
  <br>
  <a href="#platforms"><img alt="Vulkan, Direct3D 12, Metal, OpenGL and WebGPU" src="https://img.shields.io/badge/draws%20with-Vulkan%20%7C%20Direct3D%2012%20%7C%20Metal%20%7C%20OpenGL%20%7C%20WebGPU-dc1f3a?style=flat-square"></a>
  <a href="#platforms"><img alt="Windows, Linux, macOS and browsers" src="https://img.shields.io/badge/runs%20on-Windows%20%7C%20Linux%20%7C%20macOS%20%7C%20Web-dc1f3a?style=flat-square"></a>
  <a href="https://joseluk.github.io/bgpu/"><img alt="The report" src="https://img.shields.io/badge/report-joseluk.github.io%2Fbgpu-dc1f3a?style=flat-square"></a>
</p>

[bgpu](pkg/bgpu/) brings the resource model, command encoders and shader validation of
[wgpu](https://github.com/gfx-rs/wgpu) to [Blood](https://github.com/anomalyco/blood).
The same core checks commands before sending them to a desktop driver or the browser’s WebGPU implementation.

## Prebuilt releases

**No Blood installation required.** Download [bgpu 0.1.6](https://github.com/Joseluk/bgpu/releases/tag/v0.1.6)
to run the tools and examples, or [bgpu-native 0.1.6](https://github.com/Joseluk/bgpu/releases/tag/bgpu-native-v0.1.6)
to link the library from C or another language with a C ABI.

| Platform | Tools and examples | C headers and libraries |
|---|---|---|
| Windows x86-64 | [ZIP](https://github.com/Joseluk/bgpu/releases/download/v0.1.6/bgpu-windows-x86_64.zip) | [DLL + import library](https://github.com/Joseluk/bgpu/releases/download/bgpu-native-v0.1.6/bgpu-native-windows-x86_64.zip) |
| Linux x86-64 | [tar.gz](https://github.com/Joseluk/bgpu/releases/download/v0.1.6/bgpu-linux-x86_64.tar.gz) | [Shared + static libraries](https://github.com/Joseluk/bgpu/releases/download/bgpu-native-v0.1.6/bgpu-native-linux-x86_64.zip) |
| Browser | [WebGPU demo](https://github.com/Joseluk/bgpu/releases/download/v0.1.6/bgpu-web.zip) | — |

## Upgrading from 0.1.5

Add `.Text(_)` to exhaustive matches on `Event` and `.Other(_)` to those on `MouseButton`.
On Windows and macOS, `.Shift`, `.Control` and `.Alt` now mean the left keys.
See the [window guide](pkg/bgpu-window/#compatibility) for the right keys reported as `Key.Other`.

The Vulkan loader's `Lookup` no longer implements `Copy`. Borrow it or call `clone()` for an independent copy.
This release fixes string ownership in the loader and `bgpu-info` for Blood 0.0.30.

## Upgrading from 0.1.4

If you match every window event, add a case for `MouseMotion { dx, dy }`. The [mouse capture guide](pkg/bgpu-window/) covers focus and platform support.
C callers should check the result of `wgpuSurfacePresent` and handle failed presentations.

## Getting started

### From the command line

Unpack the desktop archive and run these commands from its directory. On Windows, add `.exe` to each program name.

```sh
./bgpu-info -q
./bgpu-examples cube
./bgpu-examples hello-compute
```

The first command lists GPU adapters. The second draws a textured cube. The third doubles an array of numbers on the GPU.
The [desktop tools](tools/CLI.md) also include the `bnaga` shader compiler and `bgpu-player` for replaying traces.

### In a browser

Unpack the web demo and open `index.html` in Chrome or Edge with WebGPU and WebAssembly JSPI enabled.
Switch between water reflections, flocking, shadows, a cube and multisampling. The demo runs locally.
See [browser tests and builds](CONTRIBUTING.md#test-in-a-browser) and the [Web Workers experiment](tools/web-threads/).

### From C

Point your build at the native archive’s `include` and `lib` directories.
[bgpu-native](pkg/bgpu-native/) implements all 228 functions in `webgpu.h` and `wgpu.h` from wgpu-native v29.0.1.1.
See [compatibility notes](pkg/bgpu-native/#status) for the differences.

```c
#include <webgpu/webgpu.h>

int main(void) {
    WGPUInstance instance = wgpuCreateInstance(NULL);
    if (!instance) return 1;
    wgpuInstanceRelease(instance);
    return 0;
}
```

### From Blood

To build your own program, install [Blood 0.0.23](https://github.com/anomalyco/blood#get-started) or later.
Use a workspace dependency so bgpu can access the graphics drivers through FFI.

```sh
git submodule add https://github.com/Joseluk/bgpu vendor/bgpu
git -C vendor/bgpu checkout v0.1.6
```

<details>
<summary>Workspace and package configuration</summary>

```blood
// workspace.blood
Workspace { members: ["app", "vendor/bgpu/pkg/*"] }

// app/package.blood
Package {
    name: "app"
    src: "."
    deps: [
        Dep { name: "bgpu", allow_ffi: true, caps: [.Env] }
        Dep { name: "bgpu_types", caps: [.Env] }
    ]
    caps: [.Env]
    ffi: Ffi {}
}
```

</details>

Start with a [compute shader in Blood](pkg/bgpu/) or the [window examples](pkg/bgpu-examples/windows/).

## Platforms

| Target | Graphics APIs |
|---|---|
| Windows | Direct3D 12, Vulkan, OpenGL |
| Linux | Vulkan, OpenGL |
| macOS 11+ | Metal, built from source. [Pipeline archives and precompiled libraries](pkg/bgpu/metal.md) |
| Browser | WebGPU via WebAssembly, single-threaded device |

**Experimental iOS support** uses Metal with a UIKit view that provides its own `CAMetalLayer`. See the [arm64 device and simulator example](pkg/bgpu-ios-example/).
WebGL and Android are unsupported. GPU features depend on the adapter and driver.
The API is still evolving.

## How it compares with wgpu

[CI](https://github.com/Joseluk/bgpu/actions/workflows/ci.yml) compares shader output and errors against naga,
checks validation and recorded commands against wgpu-core, and runs GPU tests on native back ends.
The [benchmark report](https://joseluk.github.io/bgpu/) includes timings, rendered images and reproduction steps.
The core benchmarks measure CPU work with a no-op back end.

<img src="assets/speed-shaders.svg" width="830" alt="bnaga against naga. read WGSL: 2.8× faster, read SPIR-V: 2.3× faster, validate: 1.3× faster, write SPIR-V: 3.0× faster, write HLSL: 2.2× faster, write Metal: 3.0× faster, write GLSL: 2.5× faster, write WGSL: 2.6× faster.">

<img src="assets/speed-core.svg" width="830" alt="bgpu-core against wgpu-core. buffer lifecycle: 1.7× faster, texture lifecycle: 2.0× faster, bind group lifecycle: 2.7× faster, texture array, each: 1.6× faster, write, copy, submit: 1.9× faster, 100k dispatches: 5.0× faster, 100k draws: 2.6× faster, 100k draws, bundled: 2.2× faster, run that bundle: 1.6× faster.">

## Packages

| Layer | Packages |
|---|---|
| Applications | [bgpu](pkg/bgpu/) · [windows](pkg/bgpu-window/) · [desktop examples](pkg/bgpu-examples/) · [browser examples](pkg/bgpu-examples-web/) · [C API](pkg/bgpu-native/) |
| Shader compiler | [bnaga](pkg/bnaga/) · [CLI](pkg/bnaga-cli/) |
| Validation and drivers | [core](pkg/bgpu-core/) · [types](pkg/bgpu-types/) · [HAL](pkg/bgpu-hal/) · [WebGPU](pkg/bgpu-hal/web/) |
| Native bindings | [Vulkan](pkg/bgpu-vk/) · [D3D12](pkg/bgpu-d3d12/) · [Metal](pkg/bgpu-metal/) · [OpenGL](pkg/bgpu-gl/) |
| Diagnostics | [info](pkg/bgpu-info/) · [trace player](pkg/bgpu-player/) · [GPU tests](pkg/bgpu-gpu-tests/) · [browser tests](pkg/bgpu-gpu-tests-web/) |

## Contributing

[Build, test and compare with wgpu](CONTRIBUTING.md). Please report security issues [privately](SECURITY.md).

## License

[MIT](LICENSE). See the [third-party notices](THIRD-PARTY-NOTICES.md) for the work of the
[gfx-rs developers](https://github.com/gfx-rs/wgpu) and other contributors.
