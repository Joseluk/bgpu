<p align="center">
  <img src="assets/logo.svg" width="220" alt="bgpu">
</p>

<p align="center">
  <b>A cross-platform, safe, pure-Blood graphics API.</b>
</p>

<p align="center">
  <a href="https://github.com/Joseluk/bgpu/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Joseluk/bgpu/ci.yml?branch=main&style=flat-square&label=ci"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-dc1f3a?style=flat-square"></a>
</p>

bgpu is a port of [wgpu](https://github.com/gfx-rs/wgpu) from Rust to
[Blood](https://github.com/anomalyco/blood). It is written in Blood and checked against the original
at every step. Only the packages that call a graphics driver use `unsafe`.

> [!WARNING]
> bgpu is at an early stage. It compiles WGSL to SPIR-V and can call Vulkan, but there is
> no graphics API on top yet.

## Status

The shader compiler comes first, because its output can be compared with naga's file by file.

- **Done:** the WGSL front end and the validator. For each of the 201 shaders in naga's test suite
  they build the same IR as naga, byte for byte, and find out the same about it. They refuse the
  invalid shaders in naga's error tests with the same message, labels and notes.
- **Done:** SPIR-V output. The words are the same as naga's for every one of those shaders that naga can
  compile to it, with the options of naga's own tests and with five other sets.
- **Done:** SPIR-V and GLSL as input too. bnaga builds the same IR or gives the same errors as naga for
  thousands of real, random and broken shaders.
- **Done:** wgpu's types: features, limits, texture formats and descriptors. Every table and rule gives
  the same answers as wgpu's.
- **Done:** bindings for all of Vulkan, whose layouts and constants match those of Rust's ash. An
  example runs a compute shader on the GPU.
- **Done:** output for Metal, HLSL, GLSL and WGSL. The text is the same as naga's, byte for byte, with
  every version of each language and dozens of sets of options.
- **Done:** the command line, which takes naga's options.
- **Done:** the rules of wgpu's core: which barriers a command needs, what memory to clear before it is
  read, and whether shaders fit their pipeline. They agree with wgpu's in millions of random steps.
- **Done:** the core's devices, resources, pipelines, copies and compute passes. Given the same calls, it
  gives the same errors as wgpu's and makes the same calls on the back end.
- **In progress:** render passes, and Vulkan and Direct3D 12 back ends.
- **After that:** wgpu's API on top, and windows.

## Getting started

You need [Blood 0.0.19](https://github.com/anomalyco/blood#get-started).

```sh
git clone https://github.com/Joseluk/bgpu && cd bgpu
blood test --release
blood build bnaga_cli.main -o bnaga
```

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

- [`bnaga`](pkg/bnaga/) is the shader compiler, the counterpart of naga, and [`bnaga-cli`](pkg/bnaga-cli/)
  its command line.
- [`bgpu-types`](pkg/bgpu-types/) has the types that every layer shares, the counterpart of wgpu-types.
- [`bgpu-core`](pkg/bgpu-core/) validates, tracks and keeps resources alive, the counterpart of wgpu-core.
- [`bgpu-hal`](pkg/bgpu-hal/) is the interface to each graphics API, the counterpart of wgpu-hal.
- [`bgpu-vk`](pkg/bgpu-vk/) has the Vulkan bindings and loader, the counterpart of ash.
- [`bnaga-parity`](pkg/bnaga-parity/), [`bgpu-types-parity`](pkg/bgpu-types-parity/) and
  [`bgpu-core-parity`](pkg/bgpu-core-parity/) write what bgpu makes of each input, to compare it with
  the original.
- [`bnaga-bench`](pkg/bnaga-bench/) times the shader compiler.

## Contributing

Bug reports and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to build,
test and compare with naga. Please report security problems [privately](SECURITY.md).

## License

[MIT](LICENSE). bgpu builds on the work of the
[gfx-rs developers](https://github.com/gfx-rs/wgpu); see the
[third-party notices](THIRD-PARTY-NOTICES.md).
