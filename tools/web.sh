#!/bin/sh
# sh tools/web.sh WGPU [off|window]
#
# Builds the examples for a browser and runs them in Chrome: off screen, or each in a canvas with its own loop. The pictures go to
# target/web. If target/web/native has those of `bgpu-examples NAME NAME.rgba`, the first are compared with them.
# WGPU is a checkout of wgpu, for the files that some examples read. Needs blood, Node, Python 3 and Chrome, and a Clang with the
# wasm32 backend and wasm-ld: set BLOOD_CC and BLOOD_WASM_LD if the ones on PATH lack it.
set -eu
usage() { echo "usage: sh tools/web.sh WGPU [off|window]" >&2; exit 2; }
[ $# -ge 1 ] && [ $# -le 2 ] || usage
mode=${2:-off}
case "$mode" in off|window) ;; *) usage ;; esac
wgpu=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."
out=target/web
mkdir -p "$out/wgpu/examples/features/src"
cp pkg/bgpu-hal/web/bgpu.js pkg/bgpu-window/web.js pkg/bgpu-examples-web/index.html "$out/"
cp "$wgpu/logo.png" "$out/wgpu/"
cp -r "$wgpu/examples/features/src/skybox" "$out/wgpu/examples/features/src/"
blood build bgpu_examples_web.run --target wasm32-unknown-unknown --emit cdylib -o "$out/examples.wasm"
rm -f "$out"/*.rgba "$out"/*.window.png
node tools/web.mjs "$out" "index.html?mode=$mode" 110
if [ "$mode" = off ] && [ -d "$out/native" ]; then python tools/web_compare.py "$out"; fi
