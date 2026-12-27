#!/bin/bash
# Run on a Mac with a GPU and the Metal toolchain installed.
set -euo pipefail
cd "$(dirname "$0")/.."
dir=$(mktemp -d)
trap 'rm -f "$dir/stage.metal" "$dir/stage.air" "$dir/stage.metallib"; rmdir "$dir"' EXIT
BGPU_TEST_MSL="$dir/stage.metal" blood test --release pkg/bgpu/metal_tests.blood
xcrun -sdk macosx metal -c "$dir/stage.metal" -o "$dir/stage.air"
xcrun -sdk macosx metallib "$dir/stage.air" -o "$dir/stage.metallib"
BGPU_TEST_METALLIB="$dir/stage.metallib" blood test --release pkg/bgpu/metal_tests.blood
