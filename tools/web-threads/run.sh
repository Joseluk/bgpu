#!/bin/sh
# sh tools/web-threads/run.sh [gpu]
set -eu
[ "$#" -eq 0 ] || { [ "$#" -eq 1 ] && [ "$1" = gpu ]; } || { echo "usage: sh tools/web-threads/run.sh [gpu]" >&2; exit 2; }
cd "$(dirname "$0")/../.."
out=target/web-threads
mkdir -p "$out"
cp tools/web-threads/index.html tools/web-threads/worker.js "$out/"
# The Windows driver needs an executable for BLOOD_WASM_LD.
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) link="$(cygpath -am "$out/threads-ld.exe")" ;;
  *) link="$PWD/$out/threads-ld" ;;
esac
rustc tools/web-threads/link.rs -o "$link"
(
  cd tools/web-threads
  BGPU_WASM_LD=${BLOOD_WASM_LD:-wasm-ld} BLOOD_WASM_LD="$link" \
    blood build moves.step --target wasm32-unknown-unknown --emit cdylib --release -o "../../$out/moves.wasm"
)
page=index.html
if [ "${1:-}" = gpu ]; then
  cp tools/web-threads/gpu.js pkg/bgpu-hal/web/bgpu.js "$out/"
  blood build bgpu_workers_web.run --target wasm32-unknown-unknown --emit cdylib --release -o "$out/gpu.wasm"
  page=index.html?gpu
fi
node tools/web.mjs "$out" "$page" 90
