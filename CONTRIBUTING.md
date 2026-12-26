# Contributing to bgpu

Issues and pull requests are welcome. For a large change, please open an issue first. Everyone here follows the
[code of conduct](CODE_OF_CONDUCT.md), and security problems go in [a private report](SECURITY.md).

## Build and test

You need [Blood 0.0.23](https://github.com/anomalyco/blood#get-started) or later.

```sh
blood test --release      # while you work
blood check && blood lint # before you commit
```

On Linux, Blood links with Clang 16 or later: `sudo apt install clang lld` on Debian and Ubuntu. On Windows it needs
Clang and the Visual Studio Build Tools, as [its guide](https://github.com/anomalyco/blood/blob/HEAD/docs/windows-bootstrap.md#install-it) says.

## Compare with naga

bgpu follows naga: it should accept the same shaders, build the same IR and report the same errors.
With Rust installed and a checkout of wgpu, run:

```sh
git clone https://github.com/gfx-rs/wgpu ../wgpu
git -C ../wgpu checkout 33b2d00cee3e58fe2b210d24bb84b57aae3c8036
sh tools/parity.sh ../wgpu
```

It runs both compilers over naga's test suite and checks that they build identical IR from every
shader and report identical errors. If a difference from naga is intended, explain it in
[`pkg/bnaga/README.md`](pkg/bnaga/README.md).

## Test on a GPU

CI has no real GPU, so run these on a machine that has one. The first four compare the back ends with
wgpu-hal's and need Rust. The last runs wgpu's own GPU tests on every adapter:

```sh
bash tools/hal-vulkan.sh
bash tools/hal-gles.sh
bash tools/hal-dx12.sh  # only on Windows
bash tools/hal-metal.sh # only on macOS
blood build bgpu_gpu_tests.main -o target/gpu-tests --release && target/gpu-tests run
```

On Linux, NVIDIA's driver gives wgpu, and so bgpu, a context of OpenGL 3.3, without compute shaders or
windows. There `hal-gles.sh` and most of the OpenGL tests fail, as wgpu's do. Use Mesa for OpenGL:

```sh
export __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json LIBGL_ALWAYS_SOFTWARE=1
bash tools/hal-gles.sh
target/gpu-tests run --backend=gl
```

A test that fails on your machine is only a bug of bgpu if it passes in wgpu. On Ubuntu 24.04 with a
GeForce RTX 5080 (driver 580.196.07), 7 tests fail with Vulkan, and the same 7 fail in wgpu. With
Mesa 25.2.8 none fails, with Vulkan or OpenGL.

## Guidelines

- Write code, comments, commits and documentation in English.
- Follow the [Blood style guide](https://github.com/anomalyco/blood/blob/HEAD/docs/blood-style.md).
- Add a test for each behavior you add or fix.
- When you port code or tests, say where they come from.

By contributing, you agree to license your work under the [MIT License](LICENSE).
