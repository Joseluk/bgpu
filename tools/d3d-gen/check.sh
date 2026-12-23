#!/bin/bash
# check.sh [OUT]: proves the bindings in pkg/bgpu-d3d12/gen.
#
# 1. They are what gen.py writes from the windows crate today.
# 2. Every constant, every interface's identifier, the place of each method in its table, and the size, alignment and
#    offsets of every struct are what Rust makes of that crate.
# 3. Blood lays each struct out that way, and each method calls the function at that place: a program changes one field at
#    a time and looks which bytes changed, and calls every method on an object whose functions say which one they are.
#
# Needs cargo, python, and blood on PATH. OUT is for what it builds; pkg/bgpu-d3d12-layout exists only while it runs.
set -euo pipefail
cd "$(dirname "$0")/../.."
native() { if command -v cygpath > /dev/null; then cygpath -m "$1"; else echo "$1"; fi; }
out=$(native "$(mkdir -p "${1:-target/d3d-gen}" && cd "${1:-target/d3d-gen}" && pwd)")
blood=$(command -v blood || command -v blood.exe)

cargo fetch --quiet --manifest-path tools/d3d-gen/layout/Cargo.toml
windows=$(native "$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/windows-0.62.2 | head -1)")

python tools/d3d-gen/gen.py "$windows"
git diff --exit-code --stat -- pkg/bgpu-d3d12/gen || { echo "pkg/bgpu-d3d12/gen is not what gen.py writes" >&2; exit 1; }

python tools/d3d-gen/gen.py "$windows" items "$out/items.rs"
BGPU_D3D12_ITEMS="$out/items.rs" CARGO_TARGET_DIR="$out/cargo" cargo run --quiet --locked --manifest-path tools/d3d-gen/layout/Cargo.toml > "$out/printed.txt"

trap 'rm -rf pkg/bgpu-d3d12-layout' EXIT
python tools/d3d-gen/gen.py "$windows" check "$out/printed.txt" pkg/bgpu-d3d12-layout
"$blood" build bgpu_d3d12_layout.main ${BLOOD_FLAGS:-} -o "$out/layout.exe"
"$out/layout.exe"
