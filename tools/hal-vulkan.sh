#!/bin/bash
# hal-vulkan.sh [OUT]: compares bgpu-hal's Vulkan back end with wgpu-hal's on the first adapter: what it reports, the
# pixels of every example that draws off screen, and the examples that check themselves. Needs a GPU, cargo, and blood on
# PATH. OUT is for what it builds and draws.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p "${1:-target/hal-vulkan}"
out=$(cd "${1:-target/hal-vulkan}" && pwd)
case $(uname -s) in MINGW* | MSYS*) out=$(cygpath -m "$out") ;; esac

blood build bgpu_hal_examples.main -o "$out/examples.exe" --release &
CARGO_TARGET_DIR="$out/cargo" cargo build --quiet --release --locked --manifest-path tools/hal-oracle/Cargo.toml --bin hal-oracle
wait $!
theirs="$out/cargo/release/hal-oracle"
failed=0
same() { if cmp "$1.bgpu" "$1.wgpu"; then echo "same: $2"; else failed=1; fi; }

"$out/examples.exe" adapters > "$out/adapters.bgpu"
"$theirs" adapters > "$out/adapters.wgpu"
same "$out/adapters" "$(wc -l < "$out/adapters.wgpu") facts of adapters"
for picture in triangle scene halmark rays mesh external layers; do
    # Not every adapter can do the last ones.
    if ! "$theirs" $picture "$out/$picture.wgpu" > /dev/null 2>&1; then echo "wgpu-hal cannot draw $picture here"; continue; fi
    if "$out/examples.exe" $picture "$out/$picture.bgpu" > /dev/null; then same "$out/$picture" "pixels of $picture"; else failed=1; fi
done
for check in compute commands interop features; do "$out/examples.exe" $check || failed=1; done
exit $failed
