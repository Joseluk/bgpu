# bnaga

The shader compiler behind bgpu, ported from [naga](https://github.com/gfx-rs/wgpu/tree/trunk/naga).
It is pure Blood, with no capabilities and no FFI.

```blood
let ast = bnaga.wgsl.parse(source, false)?
let module = bnaga.lower(ast)?
```

`parse` builds a syntax tree, and `lower` turns it into a `Module`, which is naga's IR. Both fail with
a `bnaga.wgsl.Error`, and `Error.render` turns it into text. The second argument of `parse` keeps doc
comments. `bnaga.wgsl.print` writes a syntax tree back as WGSL.

## Differences from naga

- **Hex floats:** a literal with too many significant digits is an error. naga drops the high digits
  past 128 bits without reporting it, so
  `const x: f32 = 0x1000000000000000000000000000000001p0;` compiles to `1.0`.
- **Unused types and constants:** `lower` keeps them. naga removes them at the end of its front end.
- **Errors about operands:** where naga prints its internal description of a type, bnaga prints the
  type as WGSL writes it.
- **Loops:** `while` and `for` stay in the syntax tree. naga turns them into `loop` while parsing.
