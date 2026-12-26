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

## Test in a browser

Use a browser with WebGPU and WebAssembly JSPI, Node.js, Clang with the wasm32 backend and `wasm-ld`.
Set `BLOOD_CC` and `BLOOD_WASM_LD` to the compiler and linker if needed. On Windows use Git Bash
and forward slashes in paths. Set `CHROME` to the executable to test another Chromium browser.

```sh
sh tools/web-tests.sh                         # all ordinary GPU tests
sh tools/web-tests.sh draw_indirect::         # names containing this text
node --test tools/web-queue.test.mjs          # submission order and timeouts, without a GPU
sh tools/web.sh ../wgpu window                # 60 frames per example
sh tools/web.sh ../wgpu off                   # off-screen RGBA files
```

The page runs the same Blood tests as the native executable. Each gets its own worker, a fresh WebAssembly
instance and a 90-second timeout. The page checks the adapter before starting a worker and collects WebGPU
validation errors even when the test never reads back a buffer. The tests that exhaust memory are excluded.
Four races need two Blood threads in one instance and are skipped.

Read `target/web-tests/results.json` for the verdict, time and reason for each selection. An unexpected
failure, missing adapter or selection with no runnable tests makes the command fail. Two tests deliberately
trigger errors on every back end. On NVIDIA Blackwell in Chrome and Edge the fragment test for forwarded matrix
parameters also gives red 2 instead of 3 in `rgba8unorm`. This happens with wgpu's original WGSL directly
in WebGPU too. Only that exact difference on that adapter is recorded as a known failure.

The examples use the wgpu checkout above. With native `.rgba` files in `target/web/native` and Python 3
available, the off-screen run also reports pixel differences. The comparison is informational.
See [the worker experiment](tools/web-threads/) to try a parallel simulation with shared memory.

### Package the examples

Run `sh tools/package-cli.sh` on x86-64 Linux or Windows with Git Bash. For the offline browser demo, use Node.js 22 or later.
The demo embeds the WebAssembly module and the two JavaScript hosts. Its five examples need no external files.

```sh
mkdir -p target/web
blood build bgpu_examples_web.run --target wasm32-unknown-unknown --emit cdylib -o target/web/examples.wasm
node tools/web-package.mjs target/web/examples.wasm target/bgpu-web
```

Open `target/bgpu-web/index.html` directly. Check that each selection draws a canvas, Pause and Resume work,
and Escape followed by Restart opens a fresh example. The network panel should show no HTTP requests.

## Guidelines

- Write code, comments, commits and documentation in English.
- Follow the [Blood style guide](https://github.com/anomalyco/blood/blob/HEAD/docs/blood-style.md).
- Add a test for each behavior you add or fix.
- When you port code or tests, say where they come from.

By contributing, you agree to license your work under the [MIT License](LICENSE).
