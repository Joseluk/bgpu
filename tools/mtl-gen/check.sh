#!/bin/bash
# check.sh [OUT]: proves the bindings in pkg/bgpu-metal/gen. The second part needs a Mac.
#
# 1. They are what gen.py writes from the objc2 crates today.
# 2. Every constant and struct is what Rust makes of those crates, and every message takes and gives what the Objective-C
#    runtime of this Mac says.
#
# Needs cargo and python. OUT is for what it builds.
set -euo pipefail
cd "$(dirname "$0")/../.."
native() { if command -v cygpath > /dev/null; then cygpath -m "$1"; else echo "$1"; fi; }
out=$(native "$(mkdir -p "${1:-target/mtl-gen}" && cd "${1:-target/mtl-gen}" && pwd)")
python=$(command -v python3 || command -v python)

cargo fetch --quiet --locked --manifest-path tools/mtl-gen/layout/Cargo.toml
registry=$(native "$(dirname "$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/objc2-metal-0.3.2 | head -1)")")
"$python" tools/mtl-gen/gen.py "$registry"
git diff --exit-code --stat -- pkg/bgpu-metal/gen || { echo "pkg/bgpu-metal/gen is not what gen.py writes" >&2; exit 1; }
[ "$(uname -s)" = Darwin ] || { echo "the rest needs a Mac"; exit 0; }

"$python" tools/mtl-gen/gen.py "$registry" items "$out/items.rs"
BGPU_METAL_ITEMS="$out/items.rs" CARGO_TARGET_DIR="$out/cargo" cargo run --quiet --locked --manifest-path tools/mtl-gen/layout/Cargo.toml > "$out/printed.txt"
"$python" tools/mtl-gen/gen.py "$registry" check "$out/printed.txt"
