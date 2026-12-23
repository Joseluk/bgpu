#!/bin/bash
# hal-gles.sh [OUT]: compares bgpu-hal's OpenGL back end with wgpu-hal's: through WGL on Windows, and EGL on Linux.
#
# 1. On Windows, the bindings against the crates they were made from.
# 2. What the adapter reports, what a surface of a window does on Windows, and the pixels of `triangle`, `scene`,
#    `halmark` and `layers`.
# 3. The checks of `features`, `commands` and `compute`, and windows that are drawn on, resized and closed: those of X11 and
#    Wayland on Linux. What a window shows is compared with the same drawing off screen, but for Wayland, which does not tell.
# 4. All that again as if the context lacked what most have, where that changes nothing that is seen.
#
# All ours runs with debug output on, which may only speak of what is slow. On Linux with Mesa,
# MESA_GL_VERSION_OVERRIDE=3.0 leaves only OpenGL ES to compare. Where bgpu has a newer OpenGL than wgpu-hal, a line that
# starts with `newer` says so, and the adapter may tell of more. With ANGLE set to a directory with libEGL.dll and
# libGLESv2.dll, the adapter and the pictures that OpenGL ES 3.0 can draw are compared through it too, on Windows.
# Needs cargo, and blood on PATH. OUT is for what it builds and draws.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:-target/hal-gles}
mkdir -p "$out"
out=$(cd "$out" && pwd)
exe=""
if command -v cygpath > /dev/null; then out=$(cygpath -m "$out"); exe=.exe; fi
blood=$(command -v blood || command -v blood.exe)
# Windows that nobody sees are never shown, so nothing waits for it.
export vblank_mode=0

"$blood" build bgpu_hal_examples.main -o "$out/examples$exe" --release &
CARGO_TARGET_DIR="$out/cargo" cargo build --quiet --release --locked --bin hal-oracle-gl --manifest-path tools/hal-oracle/Cargo.toml
wait $!
mine="$out/examples$exe"
theirs="$out/cargo/release/hal-oracle-gl$exe"
api=--gl
failed=0

# ours NAME ARGS...: runs an example, and complains if it fails or OpenGL does.
ours() {
    local name=$1; shift
    if ! "$mine" "$@" $api --validate > "$out/$name.out" 2> "$out/$name.err"; then echo "FAILED: $name"; tail -3 "$out/$name.err"; failed=1; fi
    # `interop` gives an image that is none, and sees it refused.
    if grep -E "GLES:|EGL '" "$out/$name.err" | grep -v "/Performance\]\|'eglCreateImageKHR'"; then echo "MESSAGES: $name"; failed=1; fi
}
same() { if cmp "$1" "$2"; then echo "same: $3"; else failed=1; fi; }

# version FACTS: that of desktop OpenGL, such as 4.6, or nothing for OpenGL ES.
version() { sed -nE 's/^A 0 driver_info ([0-9]+\.[0-9]+).*/\1/p' "$1"; }

# compare WHAT PICTURE...: the facts and some pictures.
compare() {
    local with=$1 here there newer=
    shift
    ours "$with-adapters" adapters
    "$theirs" adapters 2> /dev/null | tr -d '\r' > "$out/$with-adapters.wgpu"
    here=$(version "$out/$with-adapters.out")
    there=$(version "$out/$with-adapters.wgpu")
    if [ -n "$there" ] && [ -n "$here" ] && [ "$here" != "$there" ] && [ "$(printf '%s\n' "$here" "$there" | sort -V | tail -1)" = "$here" ]; then
        newer=1
        echo "newer: $with, OpenGL $here here and $there in wgpu-hal, so $(diff "$out/$with-adapters.wgpu" "$out/$with-adapters.out" | grep -c '^>') facts of the adapter are others"
        if grep '^F ' "$out/$with-adapters.wgpu" | grep -vxFf "$out/$with-adapters.out"; then echo "FAILED: $with lacks those features"; failed=1; fi
    else
        same "$out/$with-adapters.out" "$out/$with-adapters.wgpu" "$with, $(wc -l < "$out/$with-adapters.wgpu") facts of the adapter"
    fi
    for picture in "$@"; do
        if ! "$theirs" "$picture" "$out/$with-$picture.wgpu" > /dev/null 2>&1; then
            if [ -z "$newer" ]; then echo "FAILED: $picture in wgpu-hal"; failed=1; continue; fi
            echo "only here: $with, $picture"
            ours "$with-$picture" "$picture" "$out/$with-$picture.raw"
            # What follows is compared with it.
            cp "$out/$with-$picture.raw" "$out/$with-$picture.wgpu"
            continue
        fi
        ours "$with-$picture" "$picture" "$out/$with-$picture.raw"
        same "$out/$with-$picture.raw" "$out/$with-$picture.wgpu" "$with, pixels of $picture"
    done
}

if [ -n "$exe" ]; then bash tools/gl-gen/check.sh "$out/bindings" || failed=1; fi
compare gl triangle scene halmark layers
if [ -n "$exe" ]; then
    ours surface surface
    "$theirs" surface 2> /dev/null | tr -d '\r' > "$out/surface.wgpu"
    same "$out/surface.out" "$out/surface.wgpu" "$(wc -l < "$out/surface.wgpu") facts of surfaces"
fi
for what in compute commands features interop window; do ours "$what" "$what"; done
grep "commands:" "$out/commands.err"
echo "features: $(grep -c ": right" "$out/features.err") right, $(grep -c "cannot" "$out/features.err" || true) not there"
grep "pixels wrong" "$out/window.err"

for lacks in VERTEX_BUFFER_LAYOUT,QUERY_BUFFERS TEXTURE_STORAGE,INVALIDATE_FRAMEBUFFER,MEMORY_BARRIERS,DEBUG_FNS SRGB_CLEAR FULLY_FEATURED_INSTANCING,VERTEX_BUFFER_LAYOUT; do
    for picture in triangle scene halmark layers; do
        # Only that lets indirect draws, which `scene` has, begin with another instance.
        if [ "${lacks%%,*}$picture" = FULLY_FEATURED_INSTANCINGscene ]; then continue; fi
        ours "$lacks-$picture" "$picture" "$out/$lacks-$picture.raw" "--without=$lacks"
        cmp "$out/$lacks-$picture.raw" "$out/gl-$picture.wgpu" || failed=1
    done
    for what in commands features; do ours "$lacks-$what" "$what" "--without=$lacks"; done
    echo "the same without $lacks"
done

if [ -n "${ANGLE:-}" ]; then
    CARGO_TARGET_DIR="$out/cargo-angle" RUSTFLAGS="--cfg windows_angle" cargo build --quiet --release --locked --bin hal-oracle-gl --manifest-path tools/hal-oracle/Cargo.toml
    mkdir -p "$out/angle"
    cp "$ANGLE/libEGL.dll" "$ANGLE/libGLESv2.dll" "$out/angle/"
    cp "$mine" "$out/angle/examples.exe"
    cp "$out/cargo-angle/release/hal-oracle-gl.exe" "$out/angle/oracle.exe"
    mine="$out/angle/examples.exe" theirs="$out/angle/oracle.exe" api=--egl
    compare angle triangle layers
    ours angle-window window
    grep "pixels wrong" "$out/angle-window.err"
fi
exit $failed
