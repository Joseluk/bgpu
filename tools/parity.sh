#!/bin/sh
# Checks bnaga against naga over naga's own WGSL tests: sh tools/parity.sh WGPU_CHECKOUT
set -eu
[ $# -eq 1 ] || { echo "usage: sh tools/parity.sh WGPU_CHECKOUT" >&2; exit 2; }
wgpu=$(cd "$1" && pwd -P)
case $(uname -s) in MINGW* | MSYS*) wgpu=$(cygpath -m "$wgpu") ;; esac
cd "$(dirname "$0")/.."
out=target/parity
rm -rf "$out"
mkdir -p "$out/rebuilt"

blood build bnaga_cli.main -o "$out/bnaga"
"$out/bnaga" print "$out/rebuilt" "$wgpu"/naga/tests/in/wgsl/*.wgsl

# Use the naga in the checkout instead of downloading it again.
cargo run --release --quiet --manifest-path tools/naga-oracle/Cargo.toml \
    --config "patch.\"https://github.com/gfx-rs/wgpu\".naga.path=\"$wgpu/naga\"" \
    -- ir "$wgpu/naga/tests/in/wgsl" "$out/rebuilt"
