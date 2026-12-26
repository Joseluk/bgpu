<p align="center">
  <img src="assets/logo.svg" width="220" alt="bgpu">
</p>

<p align="center">
  <b>A cross-platform, safe, pure-Blood graphics API.</b>
</p>

<p align="center">
  <a href="https://github.com/Joseluk/bgpu/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Joseluk/bgpu/ci.yml?branch=main&style=flat-square&label=ci"></a>
  <a href="https://github.com/Joseluk/bgpu/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Joseluk/bgpu?filter=v*&style=flat-square&color=dc1f3a"></a>
  <a href="https://github.com/anomalyco/blood"><img alt="Blood 0.0.23 or later" src="https://img.shields.io/badge/blood-0.0.23%2B-dc1f3a?style=flat-square"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-dc1f3a?style=flat-square"></a>
  <br>
  <a href="#status"><img alt="Vulkan, Direct3D 12, Metal and OpenGL" src="https://img.shields.io/badge/draws%20with-Vulkan%20%7C%20Direct3D%2012%20%7C%20Metal%20%7C%20OpenGL-dc1f3a?style=flat-square"></a>
  <a href="#status"><img alt="Windows, Linux and macOS" src="https://img.shields.io/badge/runs%20on-Windows%20%7C%20Linux%20%7C%20macOS-dc1f3a?style=flat-square"></a>
  <a href="https://joseluk.github.io/bgpu/"><img alt="The report" src="https://img.shields.io/badge/report-joseluk.github.io%2Fbgpu-dc1f3a?style=flat-square"></a>
</p>

bgpu reimplements [wgpu](https://github.com/gfx-rs/wgpu) in
[Blood](https://github.com/anomalyco/blood). It checks behavior against the original as it goes.
The same core validates commands on desktop and in the browser. Each back end chooses how to get
the work to its GPU. Only the packages that call graphics drivers or the system use `unsafe`.

> [!NOTE]
> bgpu is new and moves fast. It draws with Vulkan, Direct3D 12, Metal, OpenGL and WebGPU, and its API may still change.

## Status

Every part is compared with the original. Given the same input, both have to give the same answer. CI runs
those comparisons and wgpu's GPU tests with the native back ends on virtual or software GPUs.

- **Shader compiler, done:** it reads WGSL, SPIR-V and GLSL, and writes SPIR-V, HLSL, Metal, GLSL and WGSL.
  The output is the same as naga's, byte for byte, for every shader in naga's tests and thousands of
  others, and so are the errors. So is what the command line does.
- **Types, done:** features, limits, formats and descriptors.
- **Core, working:** devices, resources, pipelines, copies, compute passes, render passes, bundles and ray
  tracing give the same errors as wgpu's and make the same calls on the back end. wgpu's own GPU
  tests are here, and none that passes in wgpu fails in bgpu. So are traces, in wgpu's own format.
- **Back ends, working:** Vulkan and Direct3D 12 report what wgpu's do and draw the same pixels, with ray
  tracing and mesh shaders too. So do OpenGL, on Windows and Linux, and Metal, on macOS 11 and later. With NVIDIA's
  driver on Linux, OpenGL lacks compute shaders and windows, as in wgpu. Metal has only run on GitHub's virtual Macs,
  which have no ray tracing or mesh shaders, so those are not tested there.
- **API, working:** what wgpu's users know, and windows on Windows, macOS, X11 and Wayland. wgpu's
  examples are here, those with ray tracing too, and draw the same pixels as in Rust.
- **Browsers** use WebGPU and WebAssembly JSPI, with the same API and window loop. In Chrome, 19 example variants
  run in a canvas. Some use the same fallback when optional features are missing. The [GPU tests](CONTRIBUTING.md#test-in-a-browser)
  have run in Chrome and Edge on Windows. There is no WebGL fallback yet. The device runs on one thread.
- **For C, new:** the library of `bgpu-native` runs programs made for wgpu-native without changing them. All of its 228
  functions are here, and it runs on Windows and Linux.
- **Missing:** `wgpu::custom`, which puts a program's own implementation behind the API, DXC linked into the program,
  a log of every call, and `--version` and `--block-ctx-dir` of naga's command line. We looked up each of the 10,519
  public items of wgpu, wgpu-core, wgpu-hal, wgpu-types and naga to know. There is nothing for iOS or Android.

## Performance

<img src="assets/speed-shaders.svg" width="830" alt="bnaga against naga. read WGSL: 2.8× faster, read SPIR-V: 2.3× faster, validate: 1.3× faster, write SPIR-V: 3.0× faster, write HLSL: 2.2× faster, write Metal: 3.0× faster, write GLSL: 2.5× faster, write WGSL: 2.6× faster.">

<img src="assets/speed-core.svg" width="830" alt="bgpu-core against wgpu-core. buffer lifecycle: 1.7× faster, texture lifecycle: 2.0× faster, bind group lifecycle: 2.7× faster, texture array, each: 1.6× faster, write, copy, submit: 1.9× faster, 100k dispatches: 5.0× faster, 100k draws: 2.6× faster, 100k draws, bundled: 2.2× faster, run that bundle: 1.6× faster.">

The core is timed alone, over a back end that does nothing: this is CPU time.
[The report](https://joseluk.github.io/bgpu/) has every time, the pictures that bgpu draws, and how to repeat
it all.

## Getting started

You need [Blood 0.0.23](https://github.com/anomalyco/blood#get-started) or later. On Windows, install it as
[its guide](https://github.com/anomalyco/blood/blob/HEAD/docs/windows-bootstrap.md#install-it) says.

```sh
git clone https://github.com/Joseluk/bgpu && cd bgpu
blood test --release
blood build bnaga_cli.main -o bnaga
```

To see it draw, run one of the examples, such as `cube`. Without a name it lists them:

```sh
blood build bgpu_examples.main -o examples
./examples cube
```

On Windows, give programs their ending: `-o bnaga.exe`, `-o examples.exe`.

### In a browser

With Chrome, Node.js, a Clang that targets wasm32 and `wasm-ld`, run the GPU tests or draw the examples
in a canvas. Only the examples need a checkout of wgpu for their assets.

```sh
sh tools/web-tests.sh
sh tools/web.sh ../wgpu window
```

[Blood on Web Workers](tools/web-threads/) is a separate experiment. It splits a simulation across
workers and can feed the results to a compute shader through bgpu. Run `sh tools/web-threads/run.sh gpu`
to check the GPU result against the CPU. The experiment also needs `rustc` for a linker helper.

### In your own project

Blood gives no fetched package access to raw memory, which every graphics driver needs, so `blood pkg add` cannot
be used. Put bgpu in your workspace instead:

```sh
git submodule add https://github.com/Joseluk/bgpu vendor/bgpu
git -C vendor/bgpu checkout v0.1.2
```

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

[`pkg/bgpu`](pkg/bgpu/) shows how to write the program.

`bnaga` takes the same arguments as naga's command line. It translates the first file to the others, or
only validates it:

```console
$ ./bnaga triangle.wgsl triangle.spv triangle.metal triangle.hlsl
$ ./bnaga triangle.wgsl
triangle.wgsl:3:23: error: expected `;`, found "}"
  |
3 |     return vec4f(0.0) }
  |                       ^ expected `;`
```

## Packages

- [`bgpu`](pkg/bgpu/) is what programs use, the counterpart of the wgpu crate.
- [`bgpu-window`](pkg/bgpu-window/) opens windows, and [`bgpu-examples`](pkg/bgpu-examples/) are wgpu's examples.
  [`bgpu-examples-web`](pkg/bgpu-examples-web/) runs them in a page, with `tools/web.sh`.
- [`bnaga`](pkg/bnaga/) is the shader compiler, the counterpart of naga, and [`bnaga-cli`](pkg/bnaga-cli/)
  its command line. It is pure Blood, so any project can [install it alone](pkg/bnaga/#install).
- [`bgpu-player`](pkg/bgpu-player/) plays traces: all that a program asked a device for, written down by bgpu or by
  wgpu. It is the counterpart of player. [`bgpu-info`](pkg/bgpu-info/) says what the GPUs of a machine can do, as wgpu-info does.
- [`bgpu-native`](pkg/bgpu-native/) is bgpu behind the C interface of `webgpu.h`, written in Blood too: a library to use in the place of wgpu-native.
- [`bgpu-types`](pkg/bgpu-types/) has the types that every layer shares, the counterpart of wgpu-types.
- [`bgpu-core`](pkg/bgpu-core/) validates, tracks and keeps resources alive, the counterpart of wgpu-core.
- [`bgpu-hal`](pkg/bgpu-hal/) is the interface to each graphics API, the counterpart of wgpu-hal.
- [`bgpu-vk`](pkg/bgpu-vk/) has the Vulkan bindings and loader, the counterpart of ash,
  [`bgpu-d3d12`](pkg/bgpu-d3d12/) those of Direct3D 12, [`bgpu-metal`](pkg/bgpu-metal/) those of Metal, and
  [`bgpu-gl`](pkg/bgpu-gl/) those of OpenGL.
- [`bgpu-hal-examples`](pkg/bgpu-hal-examples/) draws with the back ends directly,
  [`bgpu-vk-examples`](pkg/bgpu-vk-examples/) and [`bgpu-d3d12-examples`](pkg/bgpu-d3d12-examples/) with the bindings alone,
  and [`bgpu-gpu-tests`](pkg/bgpu-gpu-tests/) are wgpu's tests that need a GPU.
  [`bgpu-gpu-tests-web`](pkg/bgpu-gpu-tests-web/) runs those tests in a browser.
- [`bnaga-parity`](pkg/bnaga-parity/), [`bgpu-types-parity`](pkg/bgpu-types-parity/) and
  [`bgpu-core-parity`](pkg/bgpu-core-parity/) write what bgpu makes of each input, to compare it with
  the original.
- [`bnaga-bench`](pkg/bnaga-bench/) times the shader compiler, [`bgpu-bench`](pkg/bgpu-bench/) the API, and `tools/bench.sh`
  everything.

## Contributing

Bug reports and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to build,
test and compare with naga. Please report security problems [privately](SECURITY.md).

## License

[MIT](LICENSE). bgpu builds on the work of the
[gfx-rs developers](https://github.com/gfx-rs/wgpu); see the
[third-party notices](THIRD-PARTY-NOTICES.md).
