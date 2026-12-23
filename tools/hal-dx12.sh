#!/bin/bash
# hal-dx12.sh [OUT]: compares bgpu-hal's Direct3D 12 back end with wgpu-hal's, on the GPU and on WARP. Only for Windows.
#
# 1. What each adapter reports, and what each kind of surface of a window does.
# 2. The pixels of `triangle` and `scene` on both adapters, and of `halmark` on the GPU: WARP takes a minute for it.
# 3. The checks of `features`, `commands` and `compute`, and a window that is drawn on, resized and closed.
#
# All ours runs with the debug layer on, which must say nothing. WARP makes it warn of the memory of its own upload heaps,
# with wgpu-hal too. With DXC set to the path of a dxcompiler.dll everything is done again with it, and `mesh`, `layers`
# and `rays` are compared as well: FXC knows nothing of those. wgpu-hal loses WARP in `rays`, so only ours runs there.
# Needs cargo, and blood on PATH. OUT is for what it builds and draws.
set -euo pipefail
cd "$(dirname "$0")/.."
out=$(cygpath -m "$(mkdir -p "${1:-target/hal-dx12}" && cd "${1:-target/hal-dx12}" && pwd)")
blood=$(command -v blood || command -v blood.exe)

"$blood" build bgpu_hal_examples.main -o "$out/examples.exe" --release &
CARGO_TARGET_DIR="$out/cargo" cargo build --quiet --release --locked --manifest-path tools/hal-oracle/Cargo.toml
wait $!
theirs="$out/cargo/release/hal-oracle-dx12.exe"
failed=0

# ours NAME ARGS...: runs an example, and complains if it fails or the debug layer speaks.
ours() {
    local name=$1; shift
    if ! "$out/examples.exe" "$@" --dx12 --validate > "$out/$name.out" 2> "$out/$name.err"; then echo "FAILED: $name"; tail -3 "$out/$name.err"; failed=1; fi
    if grep "D3D12\]" "$out/$name.err" | grep -v "#1318"; then echo "MESSAGES: $name"; failed=1; fi
}
same() { if cmp "$1" "$2"; then echo "same: $3"; else failed=1; fi; }

compare() {
    local with=$1
    ours "$with-adapters" adapters
    "$theirs" adapters > "$out/$with-adapters.wgpu"
    same "$out/$with-adapters.out" "$out/$with-adapters.wgpu" "$with, $(wc -l < "$out/$with-adapters.wgpu") facts of adapters"
    for a in 0 1; do
        for picture in triangle scene halmark; do
            if [ "$a$picture" = 1halmark ]; then continue; fi
            ours "$with-$picture-$a" "$picture" "$out/$with-$picture-$a.raw" "--adapter=$a"
            "$theirs" "$picture" "$out/$with-$picture-$a.wgpu" "--adapter=$a" > /dev/null
            same "$out/$with-$picture-$a.raw" "$out/$with-$picture-$a.wgpu" "$with, pixels of $picture on adapter $a"
        done
        if [ "$with" = dxc ]; then
            for picture in mesh layers rays; do
                ours "$with-$picture-$a" "$picture" "$out/$with-$picture-$a.raw" "--adapter=$a"
                if [ "$a$picture" = 1rays ]; then continue; fi
                "$theirs" "$picture" "$out/$with-$picture-$a.wgpu" "--adapter=$a" > /dev/null
                same "$out/$with-$picture-$a.raw" "$out/$with-$picture-$a.wgpu" "$with, pixels of $picture on adapter $a"
            done
        fi
        ours "$with-compute-$a" compute "--adapter=$a"
        ours "$with-commands-$a" commands "--adapter=$a"
        grep "commands:" "$out/$with-commands-$a.err"
        ours "$with-features-$a" features "--adapter=$a"
        echo "$with, features on adapter $a: $(grep -c ": right" "$out/$with-features-$a.err") right, $(grep -c "cannot" "$out/$with-features-$a.err" || true) not there"
    done
}

compare fxc
if [ -n "${DXC:-}" ]; then WGPU_DX12_COMPILER="$DXC" compare dxc; fi
ours surface surface
"$theirs" surface > "$out/surface.wgpu"
same "$out/surface.out" "$out/surface.wgpu" "$(wc -l < "$out/surface.wgpu") facts of surfaces"
for how in hwnd visual; do ours "window-$how" window "$how"; cat "$out/window-$how.err"; done
exit $failed
