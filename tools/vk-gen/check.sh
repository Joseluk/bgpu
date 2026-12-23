#!/bin/bash
# check.sh [OUT]: proves the bindings in pkg/bgpu-vk/gen.
#
# 1. They are what gen.py writes from ash today.
# 2. Every constant, and the size, alignment and offsets of every struct, are what Rust makes of ash.
# 3. Blood lays each struct out that way: a program changes one field at a time and looks which bytes changed.
#
# Needs cargo, python, and blood on PATH. OUT is for what it builds; pkg/bgpu-vk-layout exists only while it runs.
set -euo pipefail
cd "$(dirname "$0")/../.."
native() { if command -v cygpath > /dev/null; then cygpath -m "$1"; else echo "$1"; fi; }
out=$(native "$(mkdir -p "${1:-target/vk-gen}" && cd "${1:-target/vk-gen}" && pwd)")
blood=$(command -v blood || command -v blood.exe)

cargo fetch --quiet --manifest-path tools/vk-gen/layout/Cargo.toml
ash=$(native "$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/ash-0.38.0+1.3.281 | head -1)")

python tools/vk-gen/gen.py "$ash"
git diff --exit-code --stat -- pkg/bgpu-vk/gen || { echo "pkg/bgpu-vk/gen is not what gen.py writes" >&2; exit 1; }

python tools/vk-gen/gen.py "$ash" items "$out/items.rs"
BGPU_VK_ITEMS="$out/items.rs" CARGO_TARGET_DIR="$out/cargo" cargo run --quiet --locked --manifest-path tools/vk-gen/layout/Cargo.toml > "$out/printed.txt"

trap 'rm -rf pkg/bgpu-vk-layout' EXIT
python tools/vk-gen/gen.py "$ash" check "$out/printed.txt" pkg/bgpu-vk-layout
"$blood" build bgpu_vk_layout.main ${BLOOD_FLAGS:-} -o "$out/layout.exe"
"$out/layout.exe"
