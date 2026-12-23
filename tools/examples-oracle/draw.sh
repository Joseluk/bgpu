#!/usr/bin/env bash
# Draws the pictures of bgpu-examples off screen: draw.sh PROGRAM BACKEND DIRECTORY [NAME...]
set -u
program=$1 backend=$2 out=$3; shift 3
mkdir -p "$out"
[ $# -gt 0 ] || set -- $("$program" | tr -d '\r' | grep -v '^hello')
for name in "$@"; do
    rm -f "$out/$name.rgba"
    WGPU_BACKEND=$backend WGPU_VALIDATION=${WGPU_VALIDATION:-1} timeout 60 "$program" "$name" "$out/$name.rgba" > "$out/$name.txt" 2>&1
    code=$?
    [ $code = 0 ] || echo "$name: exit $code"
    # Whatever is said is a warning of a validation layer.
    [ ! -s "$out/$name.txt" ] || head -c 1500 "$out/$name.txt"
done
