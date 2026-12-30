#!/bin/sh
# Lays out a built bgpu-native as the packages of wgpu-native are, so that one can take the place of the other.
#
#   sh tools/native-package.sh INCLUDE BUILT OUT
#
# INCLUDE has webgpu/webgpu.h and webgpu/wgpu.h, and BUILT has the libraries.
set -eu
include=$1 built=$2 out=$3
root=$(cd "$(dirname "$0")/.." && pwd)
rm -rf "$out"
mkdir -p "$out/include/webgpu" "$out/lib"
cp "$root"/pkg/bgpu-native/bgpu_*.h "$out/include/webgpu/"
cp "$include/webgpu/webgpu.h" "$include/webgpu/wgpu.h" "$out/include/webgpu/"
if [ -f "$built/wgpu_native.dll" ]; then
    cp "$built/wgpu_native.dll" "$out/lib/"
    cp "$built/wgpu_native.lib" "$out/lib/wgpu_native.dll.lib"
else
    cp "$built/libwgpu_native.so" "$out/lib/"
    # Only the names of the headers go out, so that it can be linked into a program in Blood too, which has the same runtime in it.
    ld -r --whole-archive "$built/libwgpu_native.a" --no-whole-archive --force-group-allocation -o "$built/all.o"
    objcopy -w --keep-global-symbol='wgpu*' --keep-global-symbol='bgpu_native_metal_*' --keep-global-symbol='bgpu_native_ray_*' --keep-global-symbol='bgpu_native_format_*' --keep-global-symbol='bgpu_native_surface_*' --keep-global-symbol='bgpu_native_atomic_*' --keep-global-symbol='bgpu_native_mesh_*' --keep-global-symbol='bgpu_native_spirv_*' --keep-global-symbol='bgpu_native_has_option' --keep-global-symbol='bgpu_native_request_device' --strip-debug "$built/all.o" "$built/bgpu_native.o"
    rm -f "$built/all.o"
    ar rcs "$out/lib/libwgpu_native.a" "$built/bgpu_native.o"
fi
cp "$root/pkg/bgpu-native/README.md" "$root/LICENSE" "$root/THIRD-PARTY-NOTICES.md" "$out/"
find "$out" -type f | sort
