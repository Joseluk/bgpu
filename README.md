# bgpu

A GPU API for [Blood](https://github.com/anomalyco/blood), ported from Rust's
[wgpu](https://github.com/gfx-rs/wgpu).

> [!WARNING]
> bgpu is at its very start. Today it can split WGSL into tokens. It cannot compile a shader or
> talk to a GPU yet.

## Status

| Step | wgpu crate | State |
|---|---|---|
| WGSL lexer | `naga` | Done: passes naga's lexer tests, and lexes all 201 shaders in naga's WGSL corpus without an error |
| WGSL parser, IR and validation | `naga` | Next |
| SPIR-V output | `naga` | Planned |
| Types and API validation | `wgpu-types`, `wgpu-core` | Planned |
| Vulkan backend: compute, then rendering | `wgpu-hal` | Planned |
| Windows and surfaces | `wgpu-hal` | Planned |

The shader compiler comes first because it needs no GPU and no FFI, and its output can be compared
with naga's file by file.

## Layout

| Package | What it holds |
|---|---|
| [`pkg/bnaga`](pkg/bnaga/) | The shader compiler: pure Blood, no capabilities |
| [`pkg/bnaga-cli`](pkg/bnaga-cli/) | `bnaga lex FILE...` |

## Build and test

You need Blood 0.0.19.

```sh
blood test --release
blood check && blood lint
blood build bnaga_cli.main -o bnaga
```

On Linux, plain `blood test` fails to link with GNU `ld`
([blood#59](https://github.com/anomalyco/blood/issues/59)). Use `--release`, as above.

## Differences from naga

- A hex float with too many significant digits is an error. Past 128 bits, naga drops the high digits
  without reporting it: `const x: f32 = 0x1000000000000000000000000000000001p0;` compiles to `1.0`.

## License

[Apache 2.0](LICENSE). bgpu is derived from wgpu and naga; see [NOTICE](NOTICE).
