# bnaga

The shader compiler behind bgpu, ported from [naga](https://github.com/gfx-rs/wgpu/tree/trunk/naga).
It is pure Blood, with no capabilities and no FFI.

```blood
let ast = bnaga.wgsl.parse(source, false)?
let text = bnaga.wgsl.print(ast)
```

`parse` fails with a `bnaga.wgsl.Error`, and `Error.render` turns it into text. Its second argument
keeps doc comments. `print` writes the syntax tree back as WGSL.

## Differences from naga

- **Hex floats:** a literal with too many significant digits is an error. naga drops the high digits
  past 128 bits without reporting it, so
  `const x: f32 = 0x1000000000000000000000000000000001p0;` compiles to `1.0`.
- **Loops:** `while` and `for` stay in the syntax tree. naga turns them into `loop` while parsing.
