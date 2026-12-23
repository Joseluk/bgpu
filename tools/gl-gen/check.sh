#!/bin/bash
# check.sh [OUT]: proves the bindings in pkg/bgpu-gl.
#
# 1. Those in gen are what gen.py writes from the crates today.
# 2. The type of every function, and the type and value of every constant, are what Rust makes of the crates: glow,
#    khronos-egl, glutin_wgl_sys, and windows-sys for windows.blood.
#
# Needs cargo and python, on Windows: only there are WGL's bindings compiled. OUT is for what it builds.
set -euo pipefail
cd "$(dirname "$0")/../.."
out=$(cygpath -m "$(mkdir -p "${1:-target/gl-gen}" && cd "${1:-target/gl-gen}" && pwd)")

cargo fetch --quiet --locked --manifest-path tools/gl-gen/check/Cargo.toml
crates=$(cygpath -m "$(dirname "$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/glow-0.18.0 | head -1)")")

python tools/gl-gen/gen.py "$crates"
git diff --exit-code --stat -- pkg/bgpu-gl/gen || { echo "pkg/bgpu-gl/gen is not what gen.py writes" >&2; exit 1; }

python tools/gl-gen/gen.py "$crates" items "$out/items.rs"
BGPU_GL_ITEMS="$out/items.rs" CARGO_TARGET_DIR="$out/cargo" cargo run --quiet --locked --manifest-path tools/gl-gen/check/Cargo.toml > "$out/printed.txt"
python tools/gl-gen/gen.py "$crates" check "$out/printed.txt"
