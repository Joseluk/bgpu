#!/bin/sh
# Builds the tests against the headers of wgpu-native and this library, and runs them.
#
#   sh pkg/bgpu-native/tests/run.sh INCLUDE LIBRARY [API...]
#
# INCLUDE has webgpu/webgpu.h and webgpu/wgpu.h, and LIBRARY is wgpu_native.dll or libwgpu_native.so. On Linux it needs Xlib. The APIs are vulkan, dx12 and gl: by default vulkan, and dx12 too on Windows.
# With REFERENCE, the folder of the same library of wgpu-native, the picture has to be the same bytes with both. SECONDS_OF_THREADS says how long the threads run: 10 by default.
set -e
include=$1 library=$2
shift 2
here=$(dirname "$0")
out=$(dirname "$library")/tests
mkdir -p "$out/ours"
cp "$library" "$out/ours/"
CC=${CC:-clang}
case $(uname -s) in
MINGW* | MSYS*) exe=.exe link="${library%.dll}.lib -luser32" more="-D_CRT_SECURE_NO_WARNINGS" apis="vulkan dx12" ;;
*) exe= link="-L$(dirname "$library") -lwgpu_native -lX11" more="-pthread -Wl,-rpath,\$ORIGIN" apis=vulkan ;;
esac
[ $# = 0 ] || apis=$*
for t in functions threads churn picture rays mesh window; do
    # shellcheck disable=SC2086
    "$CC" -std=gnu11 -O1 -g -Wall -Wextra -Wno-missing-field-initializers -Wno-unused-function $more -I"$include" "$here/$t.c" $link -o "$out/ours/$t$exe"
done
if [ -n "$REFERENCE" ]; then mkdir -p "$out/theirs"; cp "$out/ours/picture$exe" "$REFERENCE"/*wgpu_native.[ds]* "$out/theirs/"; fi

# Every function is called by one of the tests, but for those of what C has no way to make.
missing=
for n in $(grep -oE '"wgpu[A-Za-z0-9]+"' "$here/layout.h" | tr -d '"'); do
    case $n in wgpuExternalTexture*) continue ;; esac
    grep -qE "\b$n\b" "$here"/*.c "$here/common.h" || missing="$missing $n"
done
# These are written with their names put together.
for n in wgpuRenderPassEncoderSetBindGroup wgpuRenderBundleEncoderSetBindGroup; do missing=$(echo "$missing" | sed "s/ $n\b//"); done
[ -z "$missing" ] || { echo "no test calls:$missing"; exit 1; }

failed=0
for api in $apis; do
    echo "== $api"
    for t in "functions $api" "threads $api ${SECONDS_OF_THREADS:-10}" "churn $api" "picture picture-$api.raw $api" "rays $api" "mesh $api" "window $api"; do
        # shellcheck disable=SC2086
        set -- $t
        name=$1
        shift
        code=0
        (cd "$out/ours" && "./$name$exe" "$@") > "$out/$name-$api.txt" 2>&1 || code=$?
        # 77: there is no adapter, or no display, or it has none of what the test is about.
        [ $code = 0 ] || { [ $code = 77 ] || failed=1; echo "$name ended with $code:"; head -40 "$out/$name-$api.txt"; continue; }
        echo "$name: $(tail -1 "$out/$name-$api.txt")"
    done
    if [ -n "$REFERENCE" ]; then
        (cd "$out/theirs" && "./picture$exe" "picture-$api.raw" "$api") > /dev/null
        if cmp "$out/ours/picture-$api.raw" "$out/theirs/picture-$api.raw"; then echo "the picture is the same bytes as that of wgpu-native"; else failed=1; fi
    fi
done
exit $failed
