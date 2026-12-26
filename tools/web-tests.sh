#!/bin/sh
# Run bgpu's port of the wgpu GPU tests in Chrome. Optionally select names containing one string.
set -eu
[ "$#" -le 1 ] || { echo "usage: sh tools/web-tests.sh [FILTER]" >&2; exit 2; }
cd "$(dirname "$0")/.."
out=target/web-tests
mkdir -p "$out"
rm -f "$out/results.json"
cp pkg/bgpu-hal/web/bgpu.js pkg/bgpu-gpu-tests-web/index.html pkg/bgpu-gpu-tests-web/tests.js "$out/"
blood build bgpu_gpu_tests_web.run --target wasm32-unknown-unknown --emit cdylib -o "$out/tests.wasm"
filter=$(node -p 'encodeURIComponent(process.argv[1])' -- "${1:-}")
node tools/web.mjs "$out" "index.html?filter=$filter" 600
