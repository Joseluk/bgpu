# Contributing to bgpu

Issues and pull requests are welcome. For a large change, please open an issue first.

## Build and test

You need [Blood 0.0.19](https://github.com/anomalyco/blood#get-started).

```sh
blood test --release      # while you work
blood check && blood lint # before you commit
```

On Linux, plain `blood test` fails to link with GNU `ld`
([blood#59](https://github.com/anomalyco/blood/issues/59)), so pass `--release`.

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

## Guidelines

- Write code, comments, commits and documentation in English.
- Follow the [Blood style guide](https://github.com/anomalyco/blood/blob/main/docs/blood-style.md).
- Add a test for each behavior you add or fix.
- When you port code or tests, say where they come from.

By contributing, you agree to license your work under the [MIT License](LICENSE).
