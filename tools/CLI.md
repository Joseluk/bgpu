# bgpu desktop tools

Unpack the archive and open a terminal in this directory. You need a graphics driver to draw. You can run all four programs without installing Blood.

| Program | Try it |
|---|---|
| List the graphics adapters and their APIs | `./bgpu-info -q` |
| Draw a cube in a window | `./bgpu-examples cube` |
| Run a compute shader | `./bgpu-examples hello-compute` |
| Validate a WGSL file and write SPIR-V | `./bnaga shader.wgsl shader.spv` |
| Replay a trace you recorded | `./bgpu-player trace-directory` |

On Windows, use PowerShell and add the extension, for example `.\bgpu-examples.exe cube`. Press Escape to close the window. Run `bgpu-examples` without arguments for the full list. Some examples need optional GPU features. For bunnymark, skybox and ray_scene, set `WGPU_CHECKOUT` to a [wgpu checkout](https://github.com/gfx-rs/wgpu/tree/33b2d00cee3e58fe2b210d24bb84b57aae3c8036) for the image and model files.

For the C headers and linkable library, download [bgpu-native](https://github.com/Joseluk/bgpu/releases) separately.
